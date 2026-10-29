use crate::*;
use rosm_runtime::{
    protocol::{Event, EventEnvelope, Identity, Outcome, read_frame},
    supervision::{LaunchSpec, NativeClosure},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::CString,
    fs,
    io::{BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Explicit connection to an already-owned simulator. This session never controls physics.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SceneConfig {
    pub supervisor: PathBuf,
    pub harmonic_prefix: PathBuf,
    pub native: PathBuf,
    pub repository: PathBuf,
    pub evidence: PathBuf,
    pub identity: Identity,
    pub partition: String,
    pub world: String,
    pub width: u32,
    pub height: u32,
    /// The resource path list the coordinator resolved for this simulation,
    /// the server's `GZ_SIM_RESOURCE_PATH`; the worker resolves `model://`
    /// mesh URIs through it (#183).
    #[serde(default)]
    pub resource_paths: Vec<PathBuf>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum CameraCommand {
    Orbit { x: f64, y: f64 },
    Pan { x: f64, y: f64 },
    Zoom { amount: f64 },
    Focus { entity: u64 },
    Pick { x: f64, y: f64, sequence: u64 },
    Resize { width: u32, height: u32 },
    Visible { visible: bool },
    ResetCamera,
}

struct SharedRing {
    name: CString,
    address: *mut libc::c_void,
}
// The consumer only reads a producer-granted lease; ownership moves with SceneSession.
unsafe impl Send for SharedRing {}
impl SharedRing {
    fn create() -> Result<Self> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let name = CString::new(format!(
            "/rs{:x}{:x}",
            std::process::id(),
            nonce & 0xffffffffffff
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
        let length = MAX_SLOT_BYTES * SLOT_COUNT;
        let result = (|| {
            if unsafe { libc::ftruncate(fd, length as libc::off_t) } != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            let address = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    length,
                    libc::PROT_READ,
                    libc::MAP_SHARED,
                    fd,
                    0,
                )
            };
            if address == libc::MAP_FAILED {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(Self {
                name: name.clone(),
                address,
            })
        })();
        unsafe {
            libc::close(fd);
        }
        if result.is_err() {
            unsafe {
                libc::shm_unlink(name.as_ptr());
            }
        }
        result
    }
    fn copy(&self, range: Range<usize>) -> Vec<u8> {
        // Range was checked against the three-slot allocation and the producer holds its lease.
        unsafe {
            std::slice::from_raw_parts(self.address.cast::<u8>().add(range.start), range.len())
        }
        .to_vec()
    }
    fn unlink(&self) {
        unsafe {
            libc::shm_unlink(self.name.as_ptr());
        }
    }
}
impl Drop for SharedRing {
    fn drop(&mut self) {
        self.unlink();
        unsafe {
            libc::munmap(self.address, MAX_SLOT_BYTES * SLOT_COUNT);
        }
    }
}

/// Blocking bounded API intended for a dedicated GUI backend thread.
/// Frames are immutable owned copies; no shared-memory lease escapes `frame`.
pub struct SceneSession {
    process: Option<Child>,
    input: Option<ChildStdin>,
    events: Receiver<std::result::Result<EventEnvelope, String>>,
    ring: SharedRing,
    identity: Identity,
    next_request: u64,
    size_generation: u64,
    last_sequence: u64,
    live: bool,
}
impl SceneSession {
    pub fn start(config: SceneConfig) -> Result<Self> {
        if config.partition.is_empty()
            || config.partition.len() > 200
            || config.world.is_empty()
            || !config
                .world
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || config.identity.run.is_none()
            || config.width > MAX_WIDTH
            || config.height > MAX_HEIGHT
        {
            return Err("invalid scene identity, connection or viewport size".into());
        }
        for path in [
            &config.supervisor,
            &config.native,
            &config.repository,
            &config.harmonic_prefix,
            &config.evidence,
        ] {
            if !path.is_absolute() {
                return Err("scene paths must be absolute".into());
            }
        }
        fs::create_dir(&config.evidence)?;
        let ring = SharedRing::create()?;
        let prefix = &config.harmonic_prefix;
        let lock = fs::read(config.repository.join("runtime-inputs/harmonic/pixi.lock"))?;
        let hash = format!("{:x}", Sha256::digest(lock));
        let specification = config.evidence.join("launch.json");
        let spec = LaunchSpec {
            identity: config.identity.clone(),
            role: "scene".into(),
            required_operations: BTreeSet::from([
                "frame".into(),
                "release".into(),
                "camera".into(),
                "scene".into(),
            ]),
            executable: prefix.join("bin/python3.12"),
            args: vec![
                config
                    .repository
                    .join("workers/scene/worker.py")
                    .display()
                    .to_string(),
                specification.display().to_string(),
                config.native.display().to_string(),
                ring.name.to_str()?.into(),
                config.world.clone(),
                config.width.to_string(),
                config.height.to_string(),
            ],
            secret_argument_indices: BTreeSet::new(),
            cwd: config.repository.clone(),
            runtime_lock_sha256: hash,
            closure: NativeClosure::Harmonic,
            launch: None,
            environment: BTreeMap::from([
                (
                    "PATH".into(),
                    format!("{}:/usr/bin:/bin", prefix.join("bin").display()),
                ),
                ("CONDA_PREFIX".into(), prefix.display().to_string()),
                ("GZ_PARTITION".into(), config.partition),
                ("GZ_IP".into(), "127.0.0.1".into()),
                (
                    "GZ_SIM_RESOURCE_PATH".into(),
                    config
                        .resource_paths
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join(":"),
                ),
                (
                    "OGRE2_RESOURCE_PATH".into(),
                    prefix.join("lib/OGRE-Next").display().to_string(),
                ),
                (
                    "GZ_RENDERING_RESOURCE_PATH".into(),
                    prefix.join("share/gz/gz-rendering8").display().to_string(),
                ),
                (
                    "HOME".into(),
                    std::env::var("HOME")
                        .map_err(|_| "native Ogre rendering requires the actual user HOME")?,
                ),
                ("PYTHONUNBUFFERED".into(), "1".into()),
                ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
            ]),
        };
        spec.validate().map_err(|e| e.to_string())?;
        fs::write(&specification, serde_json::to_vec_pretty(&spec)?)?;
        let mut process = Command::new(&config.supervisor)
            .args([
                "run",
                specification.to_str().ok_or("invalid path")?,
                config
                    .evidence
                    .join("supervision")
                    .to_str()
                    .ok_or("invalid path")?,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(config.evidence.join("supervisor.stderr"))?)
            .spawn()?;
        let input = process.stdin.take();
        let stdout = process.stdout.take().ok_or("missing supervisor stdout")?;
        let (send, events) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let event = match read_frame(&mut reader) {
                    Ok(Some(bytes)) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
                    Ok(None) => Err("scene supervisor disconnected".into()),
                    Err(e) => Err(e.to_string()),
                };
                let end = event.is_err();
                if send.send(event).is_err() || end {
                    break;
                }
            }
        });
        let mut session = Self {
            process: Some(process),
            input,
            events,
            ring,
            identity: config.identity,
            next_request: 0,
            size_generation: 1,
            last_sequence: 0,
            live: true,
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        loop {
            let event =
                session.receive(deadline.saturating_duration_since(std::time::Instant::now()))?;
            if let Event::Ready { .. } = event {
                break;
            }
        }
        session.request_with_timeout("scene", json!({}), 10000)?;
        session.ring.unlink(); // Both processes now mapped: no persistent named shared memory.
        Ok(session)
    }
    fn receive(&mut self, timeout: Duration) -> Result<Event> {
        let received = self
            .events
            .recv_timeout(timeout)
            .map_err(|e| e.to_string())
            .and_then(|e| e);
        let event = match received {
            Ok(e) => e.event,
            Err(e) => {
                self.live = false;
                self.input.take();
                return Err(e.into());
            }
        };
        match &event {
            Event::Invalidated { reason, .. } | Event::Stopped { reason, .. } => {
                self.live = false;
                self.input.take();
                return Err(format!("scene invalidated: {reason}").into());
            }
            _ => {}
        }
        Ok(event)
    }
    fn request(&mut self, operation: &str, arguments: Value) -> Result<Value> {
        self.request_with_timeout(operation, arguments, 2000)
    }
    fn request_with_timeout(
        &mut self,
        operation: &str,
        arguments: Value,
        timeout_ms: u64,
    ) -> Result<Value> {
        if !self.live {
            return Err("scene session is not live".into());
        }
        self.next_request += 1;
        let id = self.next_request.to_string();
        let request = json!({"type":"request","request_id":id,"identity":self.identity,"operation":operation,"arguments":arguments,"timeout_ms":timeout_ms});
        let input = self.input.as_mut().ok_or("scene closed")?;
        serde_json::to_writer(&mut *input, &request)?;
        input.write_all(b"\n")?;
        input.flush()?;
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms + 1000);
        loop {
            match self.receive(deadline.saturating_duration_since(std::time::Instant::now()))? {
                Event::Completed {
                    request_id,
                    outcome,
                    detail,
                    ..
                } if request_id == id => {
                    if outcome == Outcome::Success {
                        return Ok(detail);
                    }
                    return Err(format!("scene request {operation} failed: {detail}").into());
                }
                Event::Rejected { request_id, reason } if request_id == id => {
                    return Err(reason.into());
                }
                _ => {}
            }
        }
    }
    pub fn frame(&mut self) -> Result<Option<OwnedFrame>> {
        let detail = self.request("frame", json!({}))?;
        if detail.get("frame").is_none_or(Value::is_null) {
            return Ok(None);
        }
        let descriptor: FrameDescriptor = match serde_json::from_value(detail["frame"].clone()) {
            Ok(value) => value,
            Err(error) => {
                self.live = false;
                self.input.take();
                return Err(error.into());
            }
        };
        let run = self.identity.run.as_ref().ok_or("missing run")?.generation;
        let result: Result<Vec<u8>> = (|| {
            let range = descriptor.validate(run, self.size_generation)?;
            if descriptor.sequence <= self.last_sequence {
                return Err("replayed scene frame".into());
            }
            Ok(self.ring.copy(range))
        })();
        // Even rejected descriptors must give their lease back. If release fails, ownership ends.
        if let Err(error) = self.request(
            "release",
            json!({"slot":descriptor.slot,"lease":descriptor.lease}),
        ) {
            self.live = false;
            self.input.take();
            return Err(error);
        }
        let pixels = match result {
            Ok(value) => value,
            Err(error) => {
                self.live = false;
                self.input.take();
                return Err(error);
            }
        };
        self.last_sequence = descriptor.sequence;
        Ok(Some(OwnedFrame { descriptor, pixels }))
    }
    pub fn command(&mut self, command: CameraCommand) -> Result<Value> {
        let detail = self.request("camera", serde_json::to_value(command)?)?;
        if let Some(generation) = detail.get("size_generation").and_then(Value::as_u64) {
            self.size_generation = generation;
        }
        Ok(detail)
    }
    pub fn scene(&mut self) -> Result<Value> {
        self.request("scene", json!({}))
    }
    pub fn stop(&mut self) -> Result<()> {
        if let Some(mut input) = self.input.take() {
            input.write_all(b"{\"type\":\"stop\"}\n")?;
            input.flush()?;
        }
        self.live = false;
        let deadline = std::time::Instant::now() + Duration::from_secs(12);
        while std::time::Instant::now() < deadline {
            if let Some(status) = self
                .process
                .as_mut()
                .ok_or("scene process missing")?
                .try_wait()?
            {
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!("scene supervisor exited {status}").into())
                };
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err("scene stop deadline exceeded; cleanup authority retains ownership".into())
    }
}
impl Drop for SceneSession {
    fn drop(&mut self) {
        self.input.take();
        if let Some(mut process) = self.process.take() {
            thread::spawn(move || {
                let _ = process.wait();
            });
        }
    }
}
