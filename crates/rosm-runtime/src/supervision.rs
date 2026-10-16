//! Independent guardian: the UI/CLI owns a supervisor pipe; the supervisor owns a
//! guardian pipe. EOF tears down the owned process group even after SIGKILL.
use crate::protocol::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchSpec {
    pub identity: Identity,
    pub role: String,
    pub required_operations: BTreeSet<String>,
    pub executable: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Exact selected environment; never inherit the GUI's Python/loader paths.
    pub environment: BTreeMap<String, String>,
    pub runtime_lock_sha256: String,
    pub closure: NativeClosure,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeClosure {
    Ros,
    Harmonic,
    Infrastructure,
}

impl LaunchSpec {
    pub fn validate(&self) -> Result<()> {
        if self.identity.context_id.is_empty()
            || self.identity.run.as_ref().is_some_and(|r| r.id.is_empty())
            || self.role.is_empty()
            || self.required_operations.is_empty()
            || self.required_operations.iter().any(String::is_empty)
            || !self.executable.is_absolute()
            || !self.cwd.is_absolute()
            || self.runtime_lock_sha256.len() != 64
            || !self
                .runtime_lock_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return Err("invalid launch identity, paths, capabilities or lock digest".into());
        }
        Ok(())
    }
}

enum Input<T> {
    Message(T),
    End(String),
}

struct Captured<R> {
    reader: R,
    file: Option<File>,
}
impl<R: Read> Read for Captured<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let count = self.reader.read(bytes)?;
        if let Some(file) = self.file.as_mut() {
            file.write_all(&bytes[..count])?;
            file.flush()?;
        }
        Ok(count)
    }
}

fn input<T: for<'de> Deserialize<'de> + Send + 'static>(
    reader: impl BufRead + Send + 'static,
    raw: Option<PathBuf>,
) -> Receiver<Input<T>> {
    let (tx, rx) = mpsc::sync_channel(QUEUE_CAPACITY);
    thread::spawn(move || {
        let raw = match raw.map(File::create).transpose() {
            Ok(file) => file,
            Err(error) => {
                let _ = tx.send(Input::End(format!("diagnostic capture failed: {error}")));
                return;
            }
        };
        let mut reader = BufReader::new(Captured { reader, file: raw });
        loop {
            let result = read_frame(&mut reader).and_then(|frame| {
                frame
                    .map(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other))
                    .transpose()
            });
            match result {
                Ok(Some(value)) => {
                    if tx.send(Input::Message(value)).is_err() {
                        return;
                    }
                }
                other => {
                    let reason = match other {
                        Ok(None) => "control pipe disconnected".into(),
                        Err(e) => e.to_string(),
                        _ => unreachable!(),
                    };
                    let _ = tx.send(Input::End(reason));
                    return;
                }
            }
        }
    });
    rx
}

struct Output {
    sender: SyncSender<Vec<u8>>,
    finished: Receiver<()>,
}
impl Output {
    fn try_send(&self, bytes: Vec<u8>) -> std::result::Result<(), mpsc::TrySendError<Vec<u8>>> {
        self.sender.try_send(bytes)
    }
    fn finish(self) {
        drop(self.sender);
        let _ = self.finished.recv_timeout(Duration::from_millis(250));
    }
}

fn output(mut writer: impl Write + Send + 'static) -> Output {
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(QUEUE_CAPACITY);
    let (finished, done) = mpsc::channel();
    thread::spawn(move || {
        for bytes in rx {
            if writer
                .write_all(&bytes)
                .and_then(|()| writer.flush())
                .is_err()
            {
                break;
            }
        }
        let _ = finished.send(());
    });
    Output {
        sender: tx,
        finished: done,
    }
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FRAME_BYTES {
        return Err("outbound frame exceeds limit".into());
    }
    Ok(bytes)
}

struct Journal {
    file: File,
    start: Instant,
    output: Output,
    identity: Identity,
    origin: String,
}

impl Journal {
    fn new(path: &Path, identity: Identity, origin: &str) -> Result<Self> {
        Ok(Self {
            file: OpenOptions::new().create_new(true).write(true).open(path)?,
            start: Instant::now(),
            output: output(io::stdout()),
            identity,
            origin: origin.into(),
        })
    }
    fn record(&mut self, kind: &str, value: impl Serialize) -> Result<()> {
        serde_json::to_writer(
            &mut self.file,
            &serde_json::json!({"elapsed_ns": self.start.elapsed().as_nanos() as u64, "kind":kind, "value":value}),
        )?;
        self.file.write_all(b"\n")?;
        self.file.flush()?;
        Ok(())
    }
    fn event(&mut self, event: Event) -> Result<()> {
        let envelope = EventEnvelope {
            stamp: Stamp {
                identity: self.identity.clone(),
                origin: self.origin.clone(),
                observed_ns: self.start.elapsed().as_nanos() as u64,
                simulation_ns: None,
            },
            event,
        };
        self.record("event", &envelope)?;
        self.output
            .try_send(encode(&envelope)?)
            .map_err(|_| "parent output disconnected or saturated")?;
        Ok(())
    }
    fn retain_event(&mut self, event: Event) {
        // On owner death there may be no consumer; durable history still matters.
        if let Err(error) = self.event(event) {
            eprintln!("event delivery: {error}");
        }
    }
}

#[derive(Debug, Serialize)]
struct Process {
    pid: i32,
    ppid: i32,
    group: i32,
    state: String,
}

fn inventory(group: i32) -> Result<Vec<Process>> {
    let result = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,pgid=,stat="])
        .process_group(0)
        .output()?;
    if !result.status.success() {
        return Err("process inventory failed".into());
    }
    let mut processes = vec![];
    for line in std::str::from_utf8(&result.stdout)?.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 4 {
            return Err("malformed process inventory".into());
        }
        let process = Process {
            pid: fields[0].parse()?,
            ppid: fields[1].parse()?,
            group: fields[2].parse()?,
            state: fields[3].into(),
        };
        if process.group == group {
            processes.push(process);
        }
    }
    Ok(processes)
}

fn signal(pid: i32, value: i32) -> io::Result<()> {
    // SAFETY: kill has no memory preconditions. Callers supply only explicitly owned PIDs/groups.
    if unsafe { libc::kill(pid, value) } == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ESRCH) {
        Ok(())
    } else {
        Err(error)
    }
}

fn cleanup(
    child: &mut Child,
    group: i32,
    journal: &mut Journal,
    reason: &str,
    in_guardian: bool,
) -> Result<()> {
    journal.record(
        "cleanup_begin",
        serde_json::json!({"reason":reason,"grace_ms":5000,"term_ms":2000,"group":group}),
    )?;
    // Signal the launcher once. Its normal handlers may forward the signal.
    if child.try_wait()?.is_none() {
        signal(child.id() as i32, libc::SIGINT)?;
    }
    let start = Instant::now();
    let mut terminated = false;
    loop {
        let _ = child.try_wait()?;
        let processes = inventory(group)?;
        journal.record("process_inventory", &processes)?;
        let survivors: Vec<_> = processes
            .iter()
            .filter(|p| !(p.state.starts_with('Z') || in_guardian && p.pid == group))
            .collect();
        if survivors.is_empty() {
            journal.record("cleanup_complete", serde_json::json!({"elapsed_ms":start.elapsed().as_millis(),"zombies":processes.iter().filter(|p| p.state.starts_with('Z')).count()}))?;
            return Ok(());
        }
        if start.elapsed() >= Duration::from_secs(7) {
            journal.record("kill_escalation", &survivors)?;
            journal.file.sync_all()?;
            // The guardian is the group leader. A surviving helper is killed even if
            // the supervisor is gone. An external observer verifies final absence.
            signal(-group, libc::SIGKILL)?;
            if in_guardian {
                unreachable!("SIGKILL includes this guardian");
            }
            thread::sleep(Duration::from_millis(50));
            let survivors: Vec<_> = inventory(group)?
                .into_iter()
                .filter(|p| !p.state.starts_with('Z'))
                .collect();
            journal.record("post_kill_inventory", &survivors)?;
            if !survivors.is_empty() {
                return Err("owned processes unresolved after SIGKILL".into());
            }
            return Ok(());
        }
        if !terminated && start.elapsed() >= Duration::from_secs(5) {
            journal.record("term_escalation", &survivors)?;
            signal(-group, libc::SIGTERM)?;
            terminated = true;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

pub fn guardian(spec_path: &Path, directory: &Path) -> Result<()> {
    let spec: LaunchSpec = serde_json::from_reader(File::open(spec_path)?)?;
    spec.validate()?;
    let group = std::process::id() as i32;
    // SAFETY: getpgrp has no preconditions. Direct invocation must never adopt
    // the caller's process group as owned execution.
    if unsafe { libc::getpgrp() } != group {
        return Err("guardian requires its own process group".into());
    }
    // SAFETY: installed before spawning threads; ignore only shutdown signals in
    // the guardian. The worker restores default handlers before exec.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGTERM, libc::SIG_IGN);
    }
    let mut journal = Journal::new(
        &directory.join("guardian.jsonl"),
        spec.identity.clone(),
        "guardian",
    )?;
    let owner = input::<Control>(BufReader::new(io::stdin()), None);
    let stderr = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(directory.join("worker.stderr"))?;
    let mut command = Command::new(&spec.executable);
    command
        .args(&spec.args)
        .current_dir(&spec.cwd)
        .env_clear()
        .envs(&spec.environment)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(stderr);
    // SAFETY: only async-signal-safe libc calls run after fork; no allocation or locks.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::signal(libc::SIGTERM, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let to_worker = output(child.stdin.take().ok_or("missing worker input")?);
    let worker = input::<WorkerMessage>(
        BufReader::new(child.stdout.take().ok_or("missing worker output")?),
        Some(directory.join("worker.stdout.jsonl")),
    );
    let mut session = Session::new(
        spec.identity,
        spec.role,
        spec.required_operations,
        spec.runtime_lock_sha256,
    );
    let result = (|| -> Result<String> {
        journal.event(Event::Started {
            guardian_pid: group as u32,
            worker_pid: child.id(),
            process_group: group as u32,
        })?;
        journal.record("process_inventory", inventory(group)?)?;
        loop {
            let expired = session.expired();
            if !expired.is_empty() {
                for event in expired {
                    journal.event(event)?;
                }
                return Err("request timeout; state unknown".into());
            }
            match owner.try_recv() {
                Ok(Input::Message(Control::Stop)) => return Ok("requested stop".into()),
                Ok(Input::Message(Control::AdvanceGeneration)) => {
                    for event in session.advance_generation()? {
                        journal.event(event)?;
                    }
                    return Ok("generation advanced; explicit replacement required".into());
                }
                Ok(Input::Message(Control::Request(request))) => match session.request(&request) {
                    Err(reason) => journal.event(Event::Rejected {
                        request_id: request.request_id,
                        reason,
                    })?,
                    Ok(()) => {
                        journal.record("request", &request)?;
                        to_worker
                            .try_send(encode(&Control::Request(request))?)
                            .map_err(|_| "worker input saturated or disconnected")?;
                    }
                },
                Ok(Input::End(reason)) => return Err(format!("owner lost: {reason}").into()),
                Err(TryRecvError::Disconnected) => return Err("owner reader disconnected".into()),
                Err(TryRecvError::Empty) => {}
            }
            match worker.try_recv() {
                Ok(Input::Message(message)) => {
                    for event in session.receive(message)? {
                        journal.event(event)?;
                    }
                }
                Ok(Input::End(reason)) => {
                    return Err(format!("worker disconnected: {reason}").into());
                }
                Err(TryRecvError::Disconnected) => return Err("worker reader disconnected".into()),
                Err(TryRecvError::Empty) => {}
            }
            if let Some(status) = child.try_wait()? {
                journal.record(
                    "worker_exit",
                    serde_json::json!({"code":status.code(),"signal":status.signal()}),
                )?;
                return Err("worker exited".into());
            }
            if session.health_expired() {
                return Err("worker handshake/heartbeat deadline exceeded".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
    })();
    let reason = match &result {
        Ok(reason) => reason.clone(),
        Err(error) => error.to_string(),
    };
    for event in session.invalidate(&reason) {
        journal.retain_event(event);
    }
    // Cleanup still runs if protocol handling or delivery failed.
    let cleanup_result = cleanup(&mut child, group, &mut journal, &reason, true);
    if cleanup_result.is_err() {
        // A journal/inventory failure must not bypass ownership enforcement.
        let _ = signal(-group, libc::SIGKILL);
    }
    cleanup_result?;
    journal.retain_event(Event::Stopped {
        reason,
        successful: result.is_ok(),
    });
    journal.file.sync_all()?;
    journal.output.finish();
    result.map(|_| ())
}

pub fn supervise(spec_path: &Path, directory: &Path) -> Result<()> {
    let spec: LaunchSpec = serde_json::from_reader(File::open(spec_path)?)?;
    spec.validate()?;
    fs::DirBuilder::new().mode(0o700).create(directory)?; // Refuse to overwrite earlier evidence.
    let directory = fs::canonicalize(directory)?;
    let spec_path = directory.join("launch.json");
    serde_json::to_writer_pretty(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&spec_path)?,
        &spec,
    )?;
    let mut journal = Journal::new(
        &directory.join("supervisor.jsonl"),
        spec.identity.clone(),
        "supervisor",
    )?;
    let stderr = File::create(directory.join("guardian.stderr"))?;
    let mut child = Command::new(std::env::current_exe()?)
        .arg("guardian")
        .arg(&spec_path)
        .arg(&directory)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(stderr)
        .spawn()?;
    let group = child.id() as i32;
    journal.record("guardian_spawned", serde_json::json!({"pid":group}))?;
    let mut to_guardian = Some(output(child.stdin.take().ok_or("missing guardian input")?));
    let guardian = input::<EventEnvelope>(
        BufReader::new(child.stdout.take().ok_or("missing guardian output")?),
        None,
    );
    let owner = input::<Control>(BufReader::new(io::stdin()), None);
    let mut pending = BTreeSet::new();
    let mut stop_at = None;
    let mut completed = None;
    let mut last_request = 0;
    let result = (|| -> Result<()> {
        loop {
            match owner.try_recv() {
                Ok(Input::Message(command)) if to_guardian.is_some() => {
                    if let Control::Request(request) = &command {
                        let number = request.request_id.parse::<u64>().unwrap_or(0);
                        if number <= last_request || pending.len() >= QUEUE_CAPACITY {
                            journal.event(Event::Rejected { request_id: request.request_id.clone(), reason: "request ID reused/out of order or supervisor capacity exhausted".into() })?;
                            continue;
                        }
                        last_request = number;
                        pending.insert(request.request_id.clone());
                    }
                    let stopping = matches!(command, Control::Stop | Control::AdvanceGeneration);
                    to_guardian
                        .as_ref()
                        .unwrap()
                        .try_send(encode(&command)?)
                        .map_err(|_| "guardian input saturated/disconnected")?;
                    if stopping {
                        to_guardian.take();
                        stop_at = Some(Instant::now());
                    }
                }
                Ok(Input::End(_)) | Err(TryRecvError::Disconnected) => {
                    to_guardian.take();
                    stop_at.get_or_insert_with(Instant::now);
                }
                _ => {}
            }
            match guardian.try_recv() {
                Ok(Input::Message(envelope)) => {
                    journal.record("guardian_observation", &envelope)?;
                    let event = envelope.event;
                    match &event {
                        Event::Completed { request_id, .. }
                        | Event::Rejected { request_id, .. } => {
                            pending.remove(request_id);
                        }
                        Event::Stopped { successful, .. } => completed = Some(*successful),
                        _ => {}
                    }
                    journal.event(event)?;
                }
                Ok(Input::End(reason)) => {
                    if completed == Some(true) {
                        return Ok(());
                    }
                    return Err(format!("guardian lost: {reason}").into());
                }
                Err(TryRecvError::Disconnected) => {
                    return Err("guardian output disconnected".into());
                }
                Err(TryRecvError::Empty) => {}
            }
            if stop_at.is_some_and(|start| start.elapsed() > Duration::from_secs(9)) {
                return Err("guardian shutdown deadline exceeded".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
    })();
    to_guardian.take();
    if let Err(error) = &result {
        journal.retain_event(Event::Invalidated {
            identity: spec.identity,
            reason: error.to_string(),
        });
        for request_id in pending {
            journal.retain_event(Event::Completed {
                request_id,
                outcome: Outcome::Failure,
                detail: serde_json::json!(error.to_string()),
            });
        }
    }
    // Independent fallback if the guardian itself was killed. This group was
    // established atomically at guardian spawn, including its startup window.
    let cleanup_result = cleanup(
        &mut child,
        group,
        &mut journal,
        "supervisor final cleanup",
        false,
    );
    if cleanup_result.is_err() {
        let _ = signal(-group, libc::SIGKILL);
    }
    cleanup_result?;
    child.wait()?;
    journal.file.sync_all()?;
    journal.output.finish();
    result
}
