use crate::*;
use rosm_runtime::{
    protocol::Identity,
    supervision::{LaunchSpec, NativeClosure},
    worker::Worker,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::CString,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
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
/// `Follow` moves the camera with the entity each frame; `None` stops (#248).
/// `Look` turns the camera around its orbit target to an absolute yaw and
/// pitch (positive looks down) in radians; the worker keeps the pitch
/// between 5 and 89 degrees (#352). `Theme` paints the ground grid, the
/// background and the world's ground planes, each as red, green and blue
/// from 0 to 1 (#356, #359).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum CameraCommand {
    Orbit {
        x: f64,
        y: f64,
    },
    Look {
        yaw: f64,
        pitch: f64,
    },
    Pan {
        x: f64,
        y: f64,
    },
    Zoom {
        amount: f64,
    },
    Focus {
        entity: u64,
    },
    Pick {
        x: f64,
        y: f64,
        sequence: u64,
    },
    Resize {
        width: u32,
        height: u32,
    },
    Visible {
        visible: bool,
    },
    ResetCamera,
    Follow {
        entity: Option<u64>,
    },
    Theme {
        grid: [f64; 3],
        sky: [f64; 3],
        ground: [f64; 3],
    },
}

/// The three-slot ring of POSIX shared memory the consumer creates and maps
/// read-only; the producer leases its slots. The Inspector's Image preview
/// uses the same ring with the observer as producer (#227).
pub struct SharedRing {
    name: CString,
    address: *mut libc::c_void,
}
// The consumer only reads a producer-granted lease; ownership moves with SceneSession.
unsafe impl Send for SharedRing {}
impl SharedRing {
    pub fn create() -> Result<Self> {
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
    pub fn name(&self) -> &str {
        self.name.to_str().unwrap_or_default()
    }
    pub fn copy(&self, range: Range<usize>) -> Vec<u8> {
        // Range was checked against the three-slot allocation and the producer holds its lease.
        unsafe {
            std::slice::from_raw_parts(self.address.cast::<u8>().add(range.start), range.len())
        }
        .to_vec()
    }
    pub fn unlink(&self) {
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
    worker: Worker,
    ring: SharedRing,
    size_generation: u64,
    last_sequence: u64,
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
        let mut worker = Worker::start(&config.supervisor, spec, &config.evidence)?;
        // The first request has the 10 s native initialization budget.
        worker.request("scene", json!({}))?;
        ring.unlink(); // Both processes now mapped: no persistent named shared memory.
        Ok(Self {
            worker,
            ring,
            size_generation: 1,
            last_sequence: 0,
        })
    }
    pub fn frame(&mut self) -> Result<Option<OwnedFrame>> {
        let detail = self.worker.request("frame", json!({}))?;
        if detail.get("frame").is_none_or(Value::is_null) {
            return Ok(None);
        }
        let descriptor: FrameDescriptor = match serde_json::from_value(detail["frame"].clone()) {
            Ok(value) => value,
            Err(error) => {
                self.worker.end();
                return Err(error.into());
            }
        };
        let run = self
            .worker
            .identity()
            .run
            .as_ref()
            .ok_or("missing run")?
            .generation;
        let result: Result<Vec<u8>> = (|| {
            let range = descriptor.validate(run, self.size_generation)?;
            if descriptor.sequence <= self.last_sequence {
                return Err("replayed scene frame".into());
            }
            Ok(self.ring.copy(range))
        })();
        // Even rejected descriptors must give their lease back. If release fails, ownership ends.
        if let Err(error) = self.worker.request(
            "release",
            json!({"slot":descriptor.slot,"lease":descriptor.lease}),
        ) {
            self.worker.end();
            return Err(error);
        }
        let pixels = match result {
            Ok(value) => value,
            Err(error) => {
                self.worker.end();
                return Err(error);
            }
        };
        self.last_sequence = descriptor.sequence;
        Ok(Some(OwnedFrame { descriptor, pixels }))
    }
    pub fn command(&mut self, command: CameraCommand) -> Result<Value> {
        let detail = self
            .worker
            .request("camera", serde_json::to_value(command)?)?;
        if let Some(generation) = detail.get("size_generation").and_then(Value::as_u64) {
            self.size_generation = generation;
        }
        Ok(detail)
    }
    /// Draw the Scene overlays (#354): each layer's world points and colour.
    pub fn overlay(&mut self, layers: Value) -> Result<Value> {
        self.worker.request("overlay", layers)
    }
    pub fn scene(&mut self) -> Result<Value> {
        self.worker.request("scene", json!({}))
    }
    pub fn stop(&mut self) -> Result<()> {
        self.worker.stop()
    }
}
