use crate::*;
use rosm_runtime::{
    context::{self, Selection},
    protocol::Identity,
    supervision::{LaunchSpec, NativeClosure},
    worker::{RequestFailed, Worker},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ffi::CString,
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BridgeConfig {
    pub supervisor: PathBuf,
    pub repository: PathBuf,
    pub ros_selection: Selection,
    pub harmonic_prefix: PathBuf,
    pub native: PathBuf,
    pub evidence: PathBuf,
    pub identity: Identity,
    pub partition: String,
    pub world: String,
    pub mappings: MappingSet,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BridgeStatus {
    pub state: String,
    pub error: Option<String>,
    /// The mapping a saturation fault names (#215), from the native's
    /// failure line; absent on every other fault and in older records.
    #[serde(default)]
    pub fault_mapping: Option<String>,
    pub identity: Identity,
    pub ros: Value,
    pub harmonic: Value,
}
/// The full ROS node name the bridge worker takes, as `workers/bridge/ros.py`
/// forms it: `rosm_bridge_` and characters 4 to 16 of the context id.
/// Each pump leg's pause when it has nothing to carry: the Harmonic leg
/// polls the sensors and the ROS leg collects commands at least this often
/// (#212, #247); the exchange budget in bridge.md is stated against it.
pub const PUMP_SLEEP_MS: u64 = 5;
/// The shared-memory segment of the bridge ROS adapter's own Fast DDS
/// profile (#247), in `adapter_policy`: about eleven 640×480 rgb8 frames, where the
/// default 512 KiB holds none and the frame crosses as UDP fragments.
pub const ROS_SHM_SEGMENT_BYTES: u64 = 10 * 1024 * 1024;
/// The most packets one exchange carries, both adapters' `MAX_BATCH`.
const MAX_BATCH: usize = 16;
pub fn node_name(identity: &Identity) -> String {
    let short: String = identity.context_id.chars().skip(4).take(12).collect();
    format!("/rosm_bridge_{short}")
}
/// A bulk mapping's ring (#213, spec #184): `buffers × max_bytes` of POSIX
/// shared memory this session creates and sizes but never maps. Both
/// adapters map it by the name `bridge.json` carries; the pump drops the
/// rings after the first round trip (both peers mapped), which unlinks them.
struct BulkRing {
    name: CString,
}
impl BulkRing {
    fn create(index: usize, bulk: &Bulk) -> Result<Self> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        // Short: macOS limits a shared-memory name to 31 characters.
        let name = CString::new(format!(
            "/rb{:x}{:x}{index}",
            std::process::id(),
            nonce & 0xffffffffff
        ))?;
        let fd = unsafe {
            libc::shm_open(
                name.as_ptr(),
                libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
                0o600,
            )
        };
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let length = u64::from(bulk.buffers) * u64::from(bulk.max_bytes);
        let truncated = unsafe { libc::ftruncate(fd, length as libc::off_t) };
        let error = std::io::Error::last_os_error();
        unsafe {
            libc::close(fd);
        }
        let ring = Self { name };
        if truncated != 0 {
            return Err(error.into());
        }
        Ok(ring)
    }
}
impl Drop for BulkRing {
    fn drop(&mut self) {
        unsafe {
            libc::shm_unlink(self.name.as_ptr());
        }
    }
}
pub struct BridgeSession {
    status: Arc<Mutex<BridgeStatus>>,
    stop: Arc<AtomicBool>,
    done: Receiver<std::result::Result<(), String>>,
}
impl BridgeSession {
    pub fn start(config: BridgeConfig) -> Result<Self> {
        config.mappings.validate()?;
        if config
            .identity
            .run
            .as_ref()
            .is_none_or(|r| r.generation == 0)
            || config.partition.is_empty()
            || config.partition.len() > 200
            || config.world.is_empty()
            || !config
                .world
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("invalid bridge run/connection identity".into());
        }
        for path in [
            &config.supervisor,
            &config.repository,
            &config.harmonic_prefix,
            &config.native,
            &config.evidence,
        ] {
            if !path.is_absolute() {
                return Err("bridge paths must be absolute".into());
            }
        }
        let resolved = context::resolve(config.ros_selection.clone()).map_err(|e| e.to_string())?;
        if resolved.identity != config.identity {
            return Err("bridge identity differs from resolved ROS context/run".into());
        }
        fs::create_dir(&config.evidence)?;
        // Adapter-local policy: ordinary workspace/observer context remains unchanged.
        let adapter_policy = json!({
            "ros_publication_mode": "ASYNCHRONOUS",
            "published_counter": "native_api_accepted",
            "shm_segment_bytes": ROS_SHM_SEGMENT_BYTES,
        });
        let mut rings = Vec::new();
        let mut names = serde_json::Map::new();
        for (index, mapping) in config.mappings.mappings.iter().enumerate() {
            if let Some(bulk) = &mapping.bulk {
                let ring = BulkRing::create(index, bulk)?;
                names.insert(mapping.id.clone(), ring.name.to_str()?.into());
                rings.push(ring);
            }
        }
        let inputs = config.evidence.join("bridge.json");
        fs::write(
            &inputs,
            serde_json::to_vec_pretty(
                &json!({"config":config,"resolved":resolved,"adapter_policy":adapter_policy,"rings":names}),
            )?,
        )?;
        let role_spec = |role: &str, closure, executable, args, environment, lock| LaunchSpec {
            identity: config.identity.clone(),
            role: role.into(),
            required_operations: BTreeSet::from(["exchange".into()]),
            executable,
            args,
            secret_argument_indices: BTreeSet::new(),
            cwd: config.repository.clone(),
            environment,
            runtime_lock_sha256: lock,
            closure,
            launch: None,
        };
        let prefix = &config.harmonic_prefix;
        let harmonic_lock = format!(
            "{:x}",
            Sha256::digest(fs::read(
                config.repository.join("runtime-inputs/harmonic/pixi.lock")
            )?)
        );
        let hspec = role_spec(
            "bridge_harmonic",
            NativeClosure::Harmonic,
            prefix.join("bin/python3.12"),
            vec![
                config
                    .repository
                    .join("workers/bridge/harmonic.py")
                    .display()
                    .to_string(),
                inputs.display().to_string(),
            ],
            BTreeMap::from([
                (
                    "PATH".into(),
                    format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
                ),
                ("CONDA_PREFIX".into(), prefix.display().to_string()),
                ("GZ_PARTITION".into(), config.partition.clone()),
                ("GZ_IP".into(), "127.0.0.1".into()),
                ("PYTHONUNBUFFERED".into(), "1".into()),
                ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
            ]),
            harmonic_lock,
        );
        let mut renv = resolved.environment.clone();
        renv.insert(
            "RMW_FASTRTPS_PUBLICATION_MODE".into(),
            adapter_policy["ros_publication_mode"]
                .as_str()
                .unwrap()
                .into(),
        );
        renv.insert(
            "ROS_LOG_DIR".into(),
            config.evidence.join("ros-logs").display().to_string(),
        );
        let rspec = role_spec(
            "bridge_ros",
            NativeClosure::Ros,
            resolved.selection.runtime_prefix.join("bin/python3.12"),
            vec![
                "-I".into(),
                "-B".into(),
                config
                    .repository
                    .join("workers/bridge/ros.py")
                    .display()
                    .to_string(),
                inputs.display().to_string(),
            ],
            renv,
            resolved.runtime_lock_sha256.clone(),
        );
        let mut harmonic =
            Worker::start(&config.supervisor, hspec, &config.evidence.join("harmonic"))?;
        let mut ros = match Worker::start(&config.supervisor, rspec, &config.evidence.join("ros")) {
            Ok(ros) => ros,
            Err(error) => {
                // The Gazebo-side adapter must not outlive a failed start.
                let _ = harmonic.stop();
                return Err(error);
            }
        };
        let status = Arc::new(Mutex::new(BridgeStatus {
            state: "initializing".into(),
            error: None,
            fault_mapping: None,
            identity: config.identity.clone(),
            ros: Value::Null,
            harmonic: Value::Null,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, stopping) = (status.clone(), stop.clone());
        let (tx, done) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let mut fault_mapping = None;
            // Two legs, one thread per adapter (#247): a frame goes to ROS as soon as the
            // Harmonic adapter hands it over, and a twist to Gazebo as soon as the ROS adapter
            // answers, instead of each waiting for the other adapter's turn and the pause.
            let failed = AtomicBool::new(false);
            let (harmonic_result, ros_result) = thread::scope(|scope| {
                // Two batches queued at most: a slow ROS leg still holds the Harmonic leg back,
                // and the ROS leg merges what is queued, so a frame does not wait behind an older batch (#257).
                let (packets_tx, packets_rx) = mpsc::sync_channel::<Vec<Value>>(2);
                let (commands_tx, commands_rx) = mpsc::channel::<Vec<Value>>();
                let (failed, shared, stopping) = (&failed, &shared, &stopping);
                let fault_mapping = &mut fault_mapping;
                let (harmonic, ros, rings) = (&mut harmonic, &mut ros, &mut rings);
                let harmonic_leg = scope.spawn(move || -> Result<()> {
                    let result = (|| -> Result<()> {
                        let mut pending = VecDeque::new();
                        while !stopping.load(Ordering::Relaxed) && !failed.load(Ordering::Relaxed) {
                            // Wake at once for ROS commands, else poll the sensors after the pause.
                            // Commands left over from a full exchange go out at once.
                            let pause = if pending.is_empty() { PUMP_SLEEP_MS } else { 0 };
                            match commands_rx.recv_timeout(Duration::from_millis(pause)) {
                                Ok(batch) => pending.extend(batch),
                                Err(RecvTimeoutError::Timeout) => {}
                                Err(RecvTimeoutError::Disconnected) => break,
                            }
                            while let Ok(batch) = commands_rx.try_recv() {
                                pending.extend(batch);
                            }
                            // Batches merged here still go out at most MAX_BATCH per exchange.
                            let take = pending.len().min(MAX_BATCH);
                            let commands: Vec<Value> = pending.drain(..take).collect();
                            let h = match harmonic
                                .request("exchange", json!({"version":1,"packets":commands}))
                            {
                                Ok(h) => h,
                                Err(e) => {
                                    *fault_mapping = e
                                        .downcast_ref::<RequestFailed>()
                                        .and_then(|f| f.detail["mapping"].as_str())
                                        .map(str::to_owned);
                                    return Err(format!("Harmonic adapter: {e}").into());
                                }
                            };
                            let packets = h
                                .get("packets")
                                .and_then(Value::as_array)
                                .ok_or("harmonic response omitted typed packets")?
                                .clone();
                            shared
                                .lock()
                                .map_err(|_| "bridge status poisoned")?
                                .harmonic = h;
                            if packets_tx.send(packets).is_err() {
                                break; // the ROS leg ended; its result carries why
                            }
                        }
                        Ok(())
                    })();
                    failed.fetch_or(result.is_err(), Ordering::Relaxed);
                    result
                });
                let ros_leg = scope.spawn(move || -> Result<()> {
                    let result = (|| -> Result<()> {
                        // The first ROS exchange waits for the first Harmonic batch, so both
                        // adapters have mapped the rings before they are dropped below.
                        let mut first = true;
                        let mut pending = VecDeque::new();
                        while !stopping.load(Ordering::Relaxed) && !failed.load(Ordering::Relaxed) {
                            let pause = if pending.is_empty() { PUMP_SLEEP_MS } else { 0 };
                            match packets_rx.recv_timeout(Duration::from_millis(pause)) {
                                Ok(batch) => pending.extend(batch),
                                // No samples: still collect the ROS side's commands after the pause.
                                Err(RecvTimeoutError::Timeout) if !first => {}
                                Err(RecvTimeoutError::Timeout) => continue,
                                Err(RecvTimeoutError::Disconnected) => break,
                            }
                            while let Ok(batch) = packets_rx.try_recv() {
                                pending.extend(batch);
                            }
                            let take = pending.len().min(MAX_BATCH);
                            let packets: Vec<Value> = pending.drain(..take).collect();
                            let r = ros
                                .request("exchange", json!({"version":1,"packets":packets}))
                                .map_err(|e| format!("ROS adapter: {e}"))?;
                            let commands = r
                                .get("packets")
                                .and_then(Value::as_array)
                                .ok_or("ROS response omitted typed packets")?
                                .clone();
                            if !commands.is_empty() && commands_tx.send(commands).is_err() {
                                break; // the Harmonic leg ended; its result carries why
                            }
                            let mut current =
                                shared.lock().map_err(|_| "bridge status poisoned")?;
                            current.state = "connected".into();
                            current.ros = r;
                            drop(current);
                            if first {
                                rings.clear(); // Both adapters mapped: no persistent named shared memory.
                                first = false;
                            }
                        }
                        Ok(())
                    })();
                    failed.fetch_or(result.is_err(), Ordering::Relaxed);
                    result
                });
                let joined = |leg: thread::ScopedJoinHandle<'_, Result<()>>| {
                    leg.join()
                        .unwrap_or_else(|_| Err("bridge pump leg panicked".into()))
                };
                (joined(harmonic_leg), joined(ros_leg))
            });
            // The Harmonic fault first: it is the one that can name a saturated mapping.
            let result = harmonic_result.and(ros_result);
            if let Err(error) = &result
                && let Ok(mut status) = shared.lock()
            {
                status.state = "faulted".into();
                status.error = Some(error.to_string());
                status.fault_mapping = fault_mapping.take();
            }
            // Always confirm both leases ended, including after exchange failure.
            // Preserve the operation fault separately from cleanup confirmation.
            let ros_cleanup = ros.stop();
            let harmonic_cleanup = harmonic.stop();
            let cleanup = ros_cleanup.and(harmonic_cleanup).map_err(|e| e.to_string());
            let outcome = result.map_err(|e| e.to_string()).and(cleanup.clone());
            if let Ok(mut status) = shared.lock() {
                status.state = if outcome.is_ok() {
                    "stopped"
                } else {
                    "faulted"
                }
                .into();
                status.error = outcome.as_ref().err().cloned();
            }
            drop(ros);
            drop(harmonic);
            let _ = tx.send(cleanup);
        });
        Ok(Self { status, stop, done })
    }
    pub fn status(&self) -> BridgeStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    pub fn stop(&mut self) -> Result<()> {
        if self.status().state == "stopped" {
            return Ok(());
        }
        self.stop.store(true, Ordering::Relaxed);
        self.done
            .recv_timeout(Duration::from_secs(25))
            .map_err(|e| e.to_string())?
            .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
        self.status
            .lock()
            .map_err(|_| "bridge status poisoned")?
            .state = "stopped".into();
        Ok(())
    }
}
impl Drop for BridgeSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
