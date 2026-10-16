//! Run ownership survives setsid/reparenting. Only matching inherited markers or
//! observed ancestry establish ownership; neither names nor ROS domains do.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub(crate) const MARKER: &str = "ROSM_OWNERSHIP_TOKEN";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct ProcessId {
    pub pid: i32,
    pub birth: u64,
    pub version: u32,
}
impl ProcessId {
    fn same_process(&self, other: &Self) -> bool {
        self.pid == other.pid && self.birth == other.birth
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Process {
    pub identity: ProcessId,
    pub ppid: i32,
    pub parent_birth: Option<u64>,
    pub group: i32,
    pub state: String,
}
impl Process {
    pub fn alive(&self) -> bool {
        !self.state.starts_with('Z')
    }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Ownership {
    pub marker: String,
    pub launcher: Option<ProcessId>,
    pub known: BTreeMap<i32, ProcessId>,
}
impl Ownership {
    pub fn new() -> Result<Self> {
        let mut bytes = [0; 32];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(Self {
            marker: bytes.iter().map(|b| format!("{b:02x}")).collect(),
            launcher: None,
            known: BTreeMap::new(),
        })
    }
    pub fn load(directory: &Path) -> Result<Self> {
        Ok(serde_json::from_reader(File::open(
            directory.join("ownership.json"),
        )?)?)
    }
    pub fn save(&self, directory: &Path) -> Result<()> {
        let temporary = directory.join(format!("ownership-{}.tmp", std::process::id()));
        serde_json::to_writer(File::create(&temporary)?, self)?;
        fs::rename(temporary, directory.join("ownership.json"))?;
        Ok(())
    }
    pub fn inventory(&mut self) -> Result<Vec<Process>> {
        let all = inventory()?;
        let mut owned = BTreeMap::new();
        for process in &all {
            let id = &process.identity;
            if self
                .known
                .get(&id.pid)
                .is_some_and(|known| known.same_process(id))
                || has_marker(id.pid, &self.marker) && identity(id.pid).as_ref() == Some(id)
            {
                owned.insert(id.pid, process.clone());
            }
        }
        loop {
            let previous = owned.len();
            for process in &all {
                if owned.get(&process.ppid).is_some_and(|parent: &Process| {
                    process.parent_birth == Some(parent.identity.birth)
                }) {
                    owned.insert(process.identity.pid, process.clone());
                }
            }
            if previous == owned.len() {
                break;
            }
        }
        for process in owned.values() {
            self.known
                .insert(process.identity.pid, process.identity.clone());
        }
        Ok(owned.into_values().collect())
    }
}

fn inventory() -> Result<Vec<Process>> {
    let result = Command::new("/bin/ps")
        .args(["-axo", "pid=,uid="])
        .process_group(0)
        .output()?;
    if !result.status.success() {
        return Err("process inventory failed".into());
    }
    let mut processes = vec![];
    // SAFETY: geteuid has no preconditions.
    let uid = unsafe { libc::geteuid() };
    for line in std::str::from_utf8(&result.stdout)?.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 2 {
            return Err("malformed process inventory".into());
        }
        if fields[1].parse::<u32>()? != uid {
            continue;
        }
        // Read birth, parent and group together. Joining stale ps parent metadata
        // to a newer PID identity could otherwise misattribute a recycled PID.
        if let Some(process) = inspect(fields[0].parse()?) {
            processes.push(process);
        }
    }
    Ok(processes)
}

#[cfg(target_os = "macos")]
fn inspect(pid: i32) -> Option<Process> {
    #[repr(C)]
    struct Info {
        bsd: libc::proc_bsdinfo,
        unique: UniqueInfo,
    }
    // SAFETY: both repr(C) structs contain only integer fields and arrays.
    let mut info: Info = unsafe { std::mem::zeroed() };
    // SAFETY: the XNU PROC_PIDT_BSDINFOWITHUNIQID API writes this exact layout.
    let count = unsafe {
        libc::proc_pidinfo(
            pid,
            18,
            0,
            (&mut info as *mut Info).cast(),
            size_of::<Info>() as i32,
        )
    };
    (count == size_of::<Info>() as i32).then(|| Process {
        identity: ProcessId {
            pid,
            birth: info.unique.unique,
            version: info.unique.version as u32,
        },
        ppid: info.bsd.pbi_ppid as i32,
        parent_birth: Some(info.unique.parent_unique),
        group: info.bsd.pbi_pgid as i32,
        state: if info.bsd.pbi_status == 5 {
            "Z".into()
        } else {
            "live".into()
        },
    })
}

#[cfg(target_os = "linux")]
fn inspect(pid: i32) -> Option<Process> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<_> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let ppid = fields.get(1)?.parse().ok()?;
    Some(Process {
        identity: ProcessId {
            pid,
            birth: fields.get(19)?.parse().ok()?,
            version: 0,
        },
        ppid,
        parent_birth: identity(ppid).map(|parent| parent.birth),
        group: fields.get(2)?.parse().ok()?,
        state: fields.first()?.to_string(),
    })
}

#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Default)]
struct UniqueInfo {
    uuid: [u8; 16],
    unique: u64,
    parent_unique: u64,
    version: i32,
    original_parent_version: i32,
    reserved: [u64; 2],
}

#[cfg(target_os = "macos")]
pub(crate) fn identity(pid: i32) -> Option<ProcessId> {
    let mut info = UniqueInfo::default();
    // XNU proc_info_private.h calls this 56-byte layout API. Flavor 17 includes
    // the kernel PID generation used by proc_signal_with_audittoken.
    // SAFETY: writable repr(C) buffer and exact size for PROC_PIDUNIQIDENTIFIERINFO.
    let count = unsafe {
        libc::proc_pidinfo(
            pid,
            17,
            0,
            (&mut info as *mut UniqueInfo).cast(),
            size_of::<UniqueInfo>() as i32,
        )
    };
    (count == size_of::<UniqueInfo>() as i32).then_some(ProcessId {
        pid,
        birth: info.unique,
        version: info.version as u32,
    })
}

#[cfg(target_os = "linux")]
pub(crate) fn identity(pid: i32) -> Option<ProcessId> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<_> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    Some(ProcessId {
        pid,
        birth: fields.get(19)?.parse().ok()?,
        version: 0,
    })
}

#[cfg(target_os = "macos")]
fn has_marker(pid: i32, token: &str) -> bool {
    // Read only in memory; never retain unrelated argv/environment values.
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut bytes = vec![0u8; 1024 * 1024];
    let mut size = bytes.len();
    // SAFETY: mib and the output buffer have the specified lengths; this is read-only.
    let result = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            bytes.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 || size < 4 {
        return false;
    }
    bytes.truncate(size);
    let argc = i32::from_ne_bytes(bytes[..4].try_into().unwrap());
    if argc < 0 {
        return false;
    }
    let mut position = 4;
    // Executable path, padding, argc argv strings, then NUL-separated environment.
    while position < size && bytes[position] != 0 {
        position += 1;
    }
    while position < size && bytes[position] == 0 {
        position += 1;
    }
    for _ in 0..argc {
        while position < size && bytes[position] != 0 {
            position += 1;
        }
        position = (position + 1).min(size);
    }
    let needle = format!("{MARKER}={token}");
    bytes[position..]
        .split(|b| *b == 0)
        .any(|entry| entry == needle.as_bytes())
}
#[cfg(target_os = "linux")]
fn has_marker(pid: i32, token: &str) -> bool {
    let needle = format!("{MARKER}={token}");
    fs::read(format!("/proc/{pid}/environ")).is_ok_and(|bytes| {
        bytes
            .split(|b| *b == 0)
            .any(|entry| entry == needle.as_bytes())
    })
}

pub(crate) fn signal(id: &ProcessId, value: i32) -> io::Result<Option<ProcessId>> {
    let Some(current) = identity(id.pid).filter(|current| id.same_process(current)) else {
        return Ok(None);
    };
    Ok(signal_identity(&current, value)?.then_some(current))
}
#[cfg(target_os = "macos")]
fn signal_identity(id: &ProcessId, value: i32) -> io::Result<bool> {
    unsafe extern "C" {
        fn proc_signal_with_audittoken(token: *mut [u32; 8], signal: i32) -> i32;
    }
    let mut token = [0; 8];
    token[5] = id.pid as u32;
    token[7] = id.version;
    // SAFETY: audit token includes the observed PID/version. XNU verifies that
    // generation under its process lock, so PID reuse cannot redirect the signal.
    let error = unsafe { proc_signal_with_audittoken(&mut token, value) };
    if error == 0 || error == libc::ESRCH {
        Ok(error == 0)
    } else {
        Err(io::Error::from_raw_os_error(error))
    }
}
#[cfg(target_os = "linux")]
fn signal_identity(id: &ProcessId, value: i32) -> io::Result<bool> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    // SAFETY: pidfd_open takes scalar arguments and returns an owned descriptor.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, id.pid, 0) } as i32;
    if fd < 0 {
        return match io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => Ok(false),
            _ => Err(io::Error::last_os_error()),
        };
    }
    // SAFETY: successful pidfd_open returned this owned descriptor.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    if identity(id.pid).as_ref() != Some(id) {
        return Ok(false);
    }
    // SAFETY: live pidfd binds signalling to that process, not a reused numeric PID.
    let result = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd.as_raw_fd(),
            value,
            std::ptr::null::<libc::siginfo_t>(),
            0,
        )
    };
    if result == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
        Ok(result == 0)
    } else {
        Err(io::Error::last_os_error())
    }
}
