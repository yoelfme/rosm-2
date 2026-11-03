//! Private, bounded original stream capture and read-only historical recovery.
//! Read timestamps describe this collector, never a total order of writers.
use crate::owned_processes;
use crate::supervision::LaunchSpec;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub(crate) const BYTE_LIMIT: usize = 1024 * 1024;
const RECORD_LIMIT: u64 = 4096;
const JOURNAL_LIMIT: u64 = 16 * 1024 * 1024;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(crate) fn monotonic_ns() -> io::Result<u64> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: writable timespec and a supported local monotonic clock.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64)
}
fn snapshot(path: &Path, value: &Value, durable: bool) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    let mut file = File::create(&temp)?;
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    file.write_all(&line)?;
    if durable {
        file.sync_all()?;
    }
    fs::rename(temp, path)?;
    if !durable {
        return Ok(());
    }
    File::open(
        path.parent()
            .ok_or_else(|| io::Error::other("missing parent"))?,
    )?
    .sync_all()
}

pub(crate) struct Capture {
    raw: File,
    index: File,
    status_path: PathBuf,
    status: Value,
}
impl Capture {
    pub(crate) fn new(
        directory: &Path,
        stream: &str,
        spec: &LaunchSpec,
        launcher: u32,
    ) -> io::Result<Self> {
        let raw_name = if stream == "stdout" {
            "worker.stdout.jsonl"
        } else {
            "worker.stderr"
        };
        let status_path = directory.join(format!("worker.{stream}.capture.json"));
        let status = json!({
            "schema_version":1,"stream":stream,"raw_file":raw_name,
            "source":{"role":spec.role,"identity":spec.identity,
                "launcher":owned_processes::identity(launcher as i32),
                "collector":owned_processes::identity(std::process::id() as i32),
                "attribution":"launcher pipe; descendants may inherit it, individual writers are not inferred"},
            "clock":{"name":"CLOCK_MONOTONIC","origin_ns":monotonic_ns()?,
                "scope":"collector host boot","meaning":"collector read completion; not writer emission time"},
            "byte_limit":BYTE_LIMIT,"record_limit":RECORD_LIMIT,"policy":"retain prefix, drain and count overflow",
            "bytes_seen":0,"bytes_retained":0,"bytes_dropped":0,"reads":0,"records_retained":0,
            "records_dropped":0,"eof":false,"closed":false
        });
        let capture = Self {
            raw: OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(directory.join(raw_name))?,
            index: OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(directory.join(format!("worker.{stream}.index.jsonl")))?,
            status_path,
            status,
        };
        snapshot(&capture.status_path, &capture.status, true)?;
        Ok(capture)
    }
    fn number(&self, key: &str) -> u64 {
        self.status[key].as_u64().unwrap_or(0)
    }
    pub(crate) fn record(&mut self, bytes: &[u8]) -> io::Result<()> {
        let read_ns = monotonic_ns()?;
        if bytes.is_empty() {
            self.status["eof"] = json!(true);
            self.status["closed"] = json!(true);
            self.raw.sync_data()?;
            self.index.sync_data()?;
            return snapshot(&self.status_path, &self.status, true);
        }
        let sequence = self.number("reads");
        let offset = self.number("bytes_retained");
        let count = if self.number("records_retained") < RECORD_LIMIT {
            bytes.len().min(BYTE_LIMIT.saturating_sub(offset as usize))
        } else {
            0
        };
        if count > 0 {
            self.raw.write_all(&bytes[..count])?;
            let mut line = serde_json::to_vec(
                &json!({"sequence":sequence,"offset":offset,"length":count,"monotonic_ns":read_ns}),
            )?;
            line.push(b'\n');
            self.index.write_all(&line)?;
            self.status["records_retained"] = json!(self.number("records_retained") + 1);
        } else {
            self.status["records_dropped"] = json!(self.number("records_dropped") + 1);
        }
        self.status["reads"] = json!(sequence + 1);
        self.status["bytes_seen"] = json!(self.number("bytes_seen") + bytes.len() as u64);
        self.status["bytes_retained"] = json!(offset + count as u64);
        self.status["bytes_dropped"] =
            json!(self.number("bytes_dropped") + (bytes.len() - count) as u64);
        snapshot(&self.status_path, &self.status, false)
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.status["closed"] = json!(true);
        if self.status["eof"] == true {
            return;
        }
        if let Err(error) = self
            .raw
            .sync_data()
            .and_then(|()| self.index.sync_data())
            .and_then(|()| snapshot(&self.status_path, &self.status, true))
        {
            eprintln!("diagnostic capture finalization: {error}");
        }
    }
}

fn credential_name(value: &str) -> bool {
    let value = value.to_ascii_lowercase().replace('_', "-");
    [
        "password",
        "passwd",
        "secret",
        "token",
        "credential",
        "authorization",
        "api-key",
        "apikey",
    ]
    .iter()
    .any(|word| value.contains(word))
}
fn credential_url(value: &str) -> bool {
    value.split_once("://").is_some_and(|(_, rest)| {
        rest.split('/')
            .next()
            .is_some_and(|authority| authority.contains('@'))
            || rest.split_once('?').is_some_and(|(_, query)| {
                query
                    .split('&')
                    .any(|pair| credential_name(pair.split('=').next().unwrap_or("")))
            })
    })
}
/// Exact argv/environment exist only in the launch caller and inherited pipe.
/// The durable form retains selected loader/domain paths, redacting other values.
pub fn public_launch(spec: &LaunchSpec) -> LaunchSpec {
    let mut public = spec.clone();
    let allowed = [
        "PATH",
        "PYTHONPATH",
        "PYTHONHOME",
        "PYTHONUNBUFFERED",
        "PYTHONDONTWRITEBYTECODE",
        "AMENT_PREFIX_PATH",
        "COLCON_PREFIX_PATH",
        "CMAKE_PREFIX_PATH",
        "CONDA_PREFIX",
        "SDKROOT",
        "PYTHONNOUSERSITE",
        "DYLD_LIBRARY_PATH",
        "LD_LIBRARY_PATH",
        "ROS_DISTRO",
        "ROS_VERSION",
        "ROS_DOMAIN_ID",
        "RMW_IMPLEMENTATION",
        "ROS_AUTOMATIC_DISCOVERY_RANGE",
        "ROS_STATIC_PEERS",
        "ROS_LOCALHOST_ONLY",
        "ROS_LOG_DIR",
        "RCUTILS_LOGGING_USE_STDOUT",
        "RCUTILS_LOGGING_BUFFERED_STREAM",
        "SKIP_DEFAULT_XML",
        "GZ_SIM_RESOURCE_PATH",
        "GZ_SIM_SYSTEM_PLUGIN_PATH",
        "GZ_RENDERING_PLUGIN_PATH",
        "GZ_PARTITION",
        // The server's declared environment (#199): prefix paths and loopback,
        // not secrets. HOME stays redacted: a console session's is the user's.
        "GZ_IP",
        "GZ_RENDERING_RESOURCE_PATH",
        "OGRE2_RESOURCE_PATH",
    ];
    let mut secrets = Vec::new();
    let mut redact_value = |name: &str, value: &mut String| {
        if !allowed.contains(&name) || credential_url(value) {
            if !value.is_empty() {
                secrets.push(value.clone());
            }
            *value = "<redacted>".into();
        }
    };
    for (name, value) in &mut public.environment {
        redact_value(name, value);
    }
    // A launch description's additions and command lines follow the same rules (#130).
    if let Some(launch) = public.launch.as_mut() {
        for (name, value) in launch.environment.iter_mut().chain(
            launch
                .processes
                .iter_mut()
                .flat_map(|p| p.environment.iter_mut()),
        ) {
            redact_value(name, value);
        }
    }
    redact_arguments(&mut public.args, &spec.secret_argument_indices, &secrets);
    if let Some(launch) = public.launch.as_mut() {
        for process in &mut launch.processes {
            // A given name:=value can land in any argument, so every argument
            // after the executable is redacted, as a program run's are (#90).
            let all = (1..process.argv.len()).collect();
            redact_arguments(&mut process.argv, &all, &secrets);
        }
    }
    public
}
pub(crate) fn redact_arguments(
    args: &mut [String],
    secret_indices: &std::collections::BTreeSet<usize>,
    secrets: &[String],
) {
    let mut redact_next = false;
    for (index, value) in args.iter_mut().enumerate() {
        let named = credential_name(value.split('=').next().unwrap_or(""));
        let sensitive = redact_next
            || credential_url(value)
            || named
            || secret_indices.contains(&index)
            || secrets.iter().any(|secret| value.contains(secret));
        redact_next = named && value.starts_with('-') && !value.contains('=');
        if sensitive {
            *value = "<redacted>".into();
        }
    }
}
pub(crate) fn metadata(directory: &Path, spec: &LaunchSpec) -> Result<()> {
    let mut binary = File::open(std::env::current_exe()?)?;
    let mut digest = Sha256::new();
    let mut bytes = [0; 65536];
    loop {
        let count = binary.read(&mut bytes)?;
        if count == 0 {
            break;
        }
        digest.update(&bytes[..count]);
    }
    snapshot(
        &directory.join("run.json"),
        &json!({
            "schema_version":1,"launch":public_launch(spec),
            "implementation":{"source_revision":env!("ROSM_SOURCE_REVISION"),"source_dirty":env!("ROSM_SOURCE_DIRTY") == "true", "binary_sha256":format!("{:x}", digest.finalize())},
            "privacy":"private run directory; original output may contain user-emitted secrets, inspect before sharing",
            "ordering":"per stream only; no total ordering across independent writers",
            "created_monotonic_ns":monotonic_ns()?
        }),
        true,
    )?;
    Ok(())
}

fn read(path: &Path, limit: u64, issues: &mut Vec<String>) -> Option<Vec<u8>> {
    match File::open(path).and_then(|file| {
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    }) {
        Ok(mut bytes) => {
            if bytes.len() as u64 > limit {
                issues.push(format!("{}: recovery read limit exceeded", path.display()));
                bytes.truncate(limit as usize);
            }
            Some(bytes)
        }
        Err(error) => {
            issues.push(format!("{}: {error}", path.display()));
            None
        }
    }
}
fn object(path: &Path, issues: &mut Vec<String>) -> Value {
    read(path, JOURNAL_LIMIT, issues)
        .and_then(|bytes| match serde_json::from_slice(&bytes) {
            Ok(value) => Some(value),
            Err(error) => {
                issues.push(format!("{}: {error}", path.display()));
                None
            }
        })
        .unwrap_or(Value::Null)
}
fn records(path: &Path, issues: &mut Vec<String>) -> Vec<Value> {
    let Some(bytes) = read(path, JOURNAL_LIMIT, issues) else {
        return vec![];
    };
    let mut rows = Vec::new();
    for (position, line) in bytes.split_inclusive(|b| *b == b'\n').enumerate() {
        if line.last() != Some(&b'\n') {
            issues.push(format!(
                "{}: incomplete final record {}",
                path.display(),
                position
            ));
            break;
        }
        match serde_json::from_slice(line) {
            Ok(value) => rows.push(value),
            Err(error) => issues.push(format!(
                "{}: invalid record {position}: {error}",
                path.display()
            )),
        }
    }
    rows
}

/// Snapshot-only: never probe live PIDs, launch processes, or replay commands.
pub fn recover(directory: &Path) -> Result<()> {
    let mut issues = Vec::new();
    let metadata = object(&directory.join("run.json"), &mut issues);
    let mut streams = Vec::new();
    for stream in ["stdout", "stderr"] {
        let mut status = object(
            &directory.join(format!("worker.{stream}.capture.json")),
            &mut issues,
        );
        let name = if stream == "stdout" {
            "worker.stdout.jsonl"
        } else {
            "worker.stderr"
        };
        let bytes = read(&directory.join(name), BYTE_LIMIT as u64, &mut issues).unwrap_or_default();
        let records = records(
            &directory.join(format!("worker.{stream}.index.jsonl")),
            &mut issues,
        );
        let mut expected_offset = 0;
        let mut previous_time = 0;
        for (sequence, record) in records.iter().enumerate() {
            let length = record["length"].as_u64().unwrap_or(0);
            let time = record["monotonic_ns"].as_u64().unwrap_or(0);
            if record["sequence"] != sequence as u64
                || record["offset"] != expected_offset
                || length == 0
                || time < previous_time
            {
                issues.push(format!("{stream}: inconsistent stream index"));
            }
            expected_offset += length;
            previous_time = time;
        }
        if expected_offset != bytes.len() as u64
            || status["bytes_retained"] != bytes.len() as u64
            || status["records_retained"] != records.len() as u64
        {
            issues.push(format!(
                "{stream}: raw bytes, index and capture counters disagree"
            ));
        }
        if status["eof"] != true {
            issues.push(format!(
                "{stream}: collector did not record EOF; unread bytes unknown"
            ));
        }
        if status["bytes_dropped"].as_u64().unwrap_or(0) > 0 {
            issues.push(format!("{stream}: bounded capture dropped bytes"));
        }
        if !status.is_object() {
            status = json!({"stream":stream});
        }
        status["raw_hex"] = json!(
            bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        status["text_preview"] = json!(String::from_utf8_lossy(&bytes));
        status["text_preview_encoding"] =
            json!("UTF-8 with replacements; raw_hex preserves original bytes");
        status["records"] = json!(records);
        streams.push(status);
    }
    let mut journals = serde_json::Map::new();
    let mut outcome = None;
    let mut termination = Value::Null;
    for origin in ["supervisor", "guardian", "reaper"] {
        let rows = records(&directory.join(format!("{origin}.jsonl")), &mut issues);
        for row in &rows {
            if row["kind"] == "worker_termination" {
                termination = row["value"].clone();
            }
            if row["kind"] == "event" && row["value"]["event"]["type"] == "stopped" {
                outcome = row["value"]["event"]["successful"].as_bool();
            }
        }
        journals.insert(origin.into(), json!(rows));
    }
    let cleanup = object(&directory.join("cleanup.json"), &mut issues);
    if cleanup["complete"] != true {
        issues.push("cleanup completion is not established".into());
    }
    let state = match outcome {
        Some(true) => "completed",
        Some(false) => "failed",
        None => "interrupted",
    };
    let report = json!({"schema_version":1,"historical":true,"live":false,"commands_replayed":0,
        "state":state,"termination":termination,"metadata":metadata,"streams":streams,"journals":journals,"cleanup":cleanup,"incomplete":issues});
    serde_json::to_writer_pretty(io::stdout(), &report)?;
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_launch_process_keeps_only_its_executable_in_the_public_form() {
        let spec: super::LaunchSpec = serde_json::from_value(serde_json::json!({
            "identity": {"context_id":"c","context_generation":1,"run":{"id":"r","generation":1}},
            "role": "workspace_operation",
            "required_operations": ["execute"],
            "executable": "",
            "args": [],
            "cwd": "/",
            "environment": {},
            "runtime_lock_sha256": "a".repeat(64),
            "closure": "ros",
            "launch": {"processes": [{"name": "node-1",
                "argv": ["/bin/node", "--ros-args", "-p", "key:=s3cret"]}]}
        }))
        .unwrap();
        let public = super::public_launch(&spec);
        assert_eq!(
            public.launch.unwrap().processes[0].argv,
            ["/bin/node", "<redacted>", "<redacted>", "<redacted>"]
        );
    }
}
