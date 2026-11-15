//! Independent cleanup authorities retain run membership and identity across
//! exec, setsid and reparenting. Pipe loss survives exceptional owner termination.
use crate::diagnostics::{self, Capture};
use crate::launch::LaunchDescription;
use crate::owned_processes::{self, Ownership};
use crate::protocol::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The cleanup error for an owned process that survived SIGKILL. The workbench
/// shows this reason next to its unresolved-after-kill state (#77).
pub const UNRESOLVED_AFTER_KILL: &str = "owned processes unresolved two seconds after SIGKILL";

/// The launch role of a console session (#100, ADR 0004): the launcher
/// attaches the user's login shell to a terminal replica. Its graceful stop
/// is a hangup before the interrupt every other role gets.
pub const CONSOLE_ROLE: &str = "console_session";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchSpec {
    pub identity: Identity,
    pub role: String,
    pub required_operations: BTreeSet<String>,
    /// The launcher; empty for the launch kind.
    #[serde(default)]
    pub executable: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    /// Positions carrying opaque credentials not inferable from argument names.
    #[serde(default)]
    pub secret_argument_indices: BTreeSet<usize>,
    pub cwd: PathBuf,
    /// Exact selected environment; never inherit the GUI's Python/loader paths.
    pub environment: BTreeMap<String, String>,
    pub runtime_lock_sha256: String,
    pub closure: NativeClosure,
    /// The launch kind (#130): the guardian starts every process of this
    /// description itself, and there is no launcher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<LaunchDescription>,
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
            || self
                .secret_argument_indices
                .iter()
                .any(|i| *i >= self.args.len())
            || !self.launcher_or_launch_is_valid()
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
    /// A launcher has an absolute executable. A launch has no launcher, at
    /// least one process, and process names that are distinct folder names.
    fn launcher_or_launch_is_valid(&self) -> bool {
        let Some(launch) = &self.launch else {
            return self.executable.is_absolute();
        };
        let names: BTreeSet<_> = launch.processes.iter().map(|p| &p.name).collect();
        self.executable.as_os_str().is_empty()
            && self.args.is_empty()
            && !launch.processes.is_empty()
            && names.len() == launch.processes.len()
            && launch.processes.iter().all(|p| {
                !p.argv.is_empty()
                    && !p.name.is_empty()
                    && p.name != "."
                    && p.name != ".."
                    && !p.name.contains('/')
            })
    }
}

enum Input<T> {
    Message(T),
    End(String),
}

struct Captured<R> {
    reader: R,
    capture: Option<Capture>,
}
impl<R: Read> Read for Captured<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let count = self.reader.read(bytes)?;
        // Diagnostics are best effort: a capture error ends the capture, never the pipe (#370).
        if let Some(Err(error)) = self.capture.as_mut().map(|c| c.record(&bytes[..count])) {
            eprintln!("diagnostic capture stopped: {error}");
            self.capture = None;
        }
        Ok(count)
    }
}

/// Frames from `reader` as a queue; every queued frame also sends on `wake`,
/// so a loop that waits on the wake channel handles a frame when it arrives
/// instead of on its next periodic check (#218).
fn input<T: for<'de> Deserialize<'de> + Send + 'static>(
    reader: impl BufRead + Send + 'static,
    capture: Option<Capture>,
    wake: mpsc::Sender<()>,
) -> Receiver<Input<T>> {
    let (tx, rx) = mpsc::sync_channel(QUEUE_CAPACITY);
    thread::spawn(move || {
        let mut reader = BufReader::new(Captured { reader, capture });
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
                    let _ = wake.send(());
                }
                other => {
                    let reason = match other {
                        Ok(None) => "control pipe disconnected".into(),
                        Err(e) => e.to_string(),
                        _ => unreachable!(),
                    };
                    let _ = tx.send(Input::End(reason));
                    let _ = wake.send(());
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

/// Bridge packets as the journal keeps them (#364): about 120 exchanges a
/// second per leg would otherwise grow the journals by GBs a run. The count,
/// the byte size and the image stamps stay; the bridge check reads the stamps.
fn summarize_packets(value: &mut serde_json::Value) {
    if let Some(packets) = value.get("packets").and_then(|p| p.as_array()) {
        let image_stamps: Vec<_> = packets
            .iter()
            .filter(|q| q["mapping"] == "image")
            .map(|q| q["stamp_ns"].clone())
            .collect();
        value["packets"] = serde_json::json!({"count": packets.len(),
            "bytes": value["packets"].to_string().len(), "image_stamps": image_stamps});
    }
}

/// A request as the journal keeps it: a Scene `overlay` request over 512
/// bytes, its points at several hertz, becomes its size and element count,
/// so the payload does not fill the journal (#350). Bridge packets become a
/// summary (#364). Other requests stay in full.
fn journaled(request: &Request) -> serde_json::Value {
    let mut row = serde_json::json!(request);
    summarize_packets(&mut row["arguments"]);
    let bytes = row["arguments"].to_string().len();
    if request.operation == "overlay" && bytes > 512 {
        let items = match &request.arguments {
            serde_json::Value::Array(items) => items.len(),
            serde_json::Value::Object(items) => items.len(),
            _ => 1,
        };
        row["arguments"] = serde_json::json!({"summary": {"bytes": bytes, "items": items}});
    }
    row
}

/// An event as the journal keeps it: a Scene feed (#354), several a second
/// with a scan's ranges, becomes one row of its topic, type, stamp, item
/// count and byte size; the parent still gets the full feed (#362).
fn journaled_event(envelope: &EventEnvelope) -> serde_json::Value {
    let mut row = serde_json::json!(envelope);
    if let Event::SceneFeed { feed } = &envelope.event {
        let items = (feed["ranges"].as_array())
            .or(feed["transforms"].as_array())
            .map_or(1, Vec::len);
        row["event"]["feed"] = serde_json::json!({
            "topic": feed["topic"], "type": feed["type"], "stamp_ns": feed["stamp_ns"],
            "summary": {"bytes": feed.to_string().len(), "items": items},
        });
    }
    if let Event::Completed { .. } = &envelope.event {
        summarize_packets(&mut row["event"]["detail"]);
    }
    row
}

struct Journal {
    file: File,
    start: u64,
    output: Output,
    identity: Identity,
    origin: String,
    /// The latest /clock stamp the worker sent; every event carries it (#260).
    simulation_ns: Option<u64>,
}

impl Journal {
    fn new(path: &Path, identity: Identity, origin: &str) -> Result<Self> {
        let mut journal = Self {
            file: OpenOptions::new().create_new(true).write(true).open(path)?,
            start: monotonic_ns()?,
            output: output(io::stdout()),
            identity,
            origin: origin.into(),
            simulation_ns: None,
        };
        journal.record("journal_clock", serde_json::json!({"pid":std::process::id(),"clock":"CLOCK_MONOTONIC","origin_ns":journal.start}))?;
        Ok(journal)
    }
    fn record(&mut self, kind: &str, value: impl Serialize) -> Result<()> {
        let observed_ns = monotonic_ns()?;
        // One write per line: serde_json on an unbuffered File writes each token (#261).
        let mut line = serde_json::to_vec(
            &serde_json::json!({"elapsed_ns": observed_ns - self.start, "monotonic_ns":observed_ns, "kind":kind, "value":value}),
        )?;
        line.push(b'\n');
        self.file.write_all(&line)?;
        Ok(())
    }
    fn event(&mut self, event: Event) -> Result<()> {
        let envelope = EventEnvelope {
            stamp: Stamp {
                identity: self.identity.clone(),
                origin: self.origin.clone(),
                observed_ns: monotonic_ns()? - self.start,
                simulation_ns: self.simulation_ns,
            },
            event,
        };
        self.record("event", journaled_event(&envelope))?;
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

fn monotonic_ns() -> io::Result<u64> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: writable timespec; CLOCK_MONOTONIC is shared across local processes.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64)
}

fn ownership_lock(directory: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join("ownership.lock"))?;
    // SAFETY: live owned file descriptor. Closing the file releases the lock,
    // including on SIGKILL, allowing another cleanup authority to take over.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(file)
}

#[derive(Deserialize, Serialize)]
struct CleanupState {
    start_ns: u64,
    term_at_ns: u64,
    kill_at_ns: u64,
    nominal_kill_at_ns: u64,
    term_dispatched_ns: Option<u64>,
    #[serde(default)]
    kill_dispatched_ns: Option<u64>,
    graceful_claimed: bool,
    term_claimed: bool,
    kill_claimed: bool,
    complete: bool,
}
impl CleanupState {
    fn save(&self, directory: &Path) -> Result<()> {
        let temporary = directory.join(format!("cleanup-{}.tmp", std::process::id()));
        let file = File::create(&temporary)?;
        serde_json::to_writer(&file, self)?;
        file.sync_all()?;
        fs::rename(temporary, directory.join("cleanup.json"))?;
        Ok(())
    }
}

fn dispatch(id: &owned_processes::ProcessId, signal: i32, journal: &mut Journal) -> Result<bool> {
    match owned_processes::signal(id, signal) {
        Ok(actual) => {
            journal.record("signal_result", serde_json::json!({"expected":id,"actual":actual,"signal":signal,"dispatched":actual.is_some()}))?;
            Ok(actual.is_some())
        }
        Err(error) => {
            journal.record(
                "signal_error",
                serde_json::json!({"identity":id,"signal":signal,"error":error.to_string()}),
            )?;
            Ok(false)
        }
    }
}

fn dispatch_kill(
    id: &owned_processes::ProcessId,
    targets: &mut BTreeSet<(i32, u64)>,
    signal: impl FnOnce(&owned_processes::ProcessId) -> Result<bool>,
) -> Result<()> {
    let birth = (id.pid, id.birth);
    // An exec can invalidate the audit version between identity refresh and the
    // native syscall. Only an actual dispatch suppresses another fresh attempt;
    // a logged no-op/error must remain retryable within the original deadline.
    if !targets.contains(&birth) && signal(id)? {
        targets.insert(birth);
    }
    Ok(())
}

/// The one stop schedule of every owned run (#129): the graceful signals at
/// once, the terminate `GRACE_NS` later and the kill `TERM_NS` after the
/// terminate, each signal sent to every surviving owned process.
pub const GRACE_NS: u64 = 5_000_000_000;
pub const TERM_NS: u64 = 5_000_000_000;

/// The signals of the graceful stop step, in order. A console session's
/// launcher gets a hangup first, the terminal convention for an interactive
/// shell, then the interrupt every role gets. The terminate and kill steps
/// and their timings are the same for every role.
pub fn graceful_signals(role: &str) -> &'static [libc::c_int] {
    if role == CONSOLE_ROLE {
        &[libc::SIGHUP, libc::SIGINT]
    } else {
        &[libc::SIGINT]
    }
}

fn cleanup(
    child: Option<&mut Child>,
    directory: &Path,
    journal: &mut Journal,
    reason: &str,
    role: &str,
) -> Result<()> {
    let result = scheduled_cleanup(child, directory, journal, reason, role);
    if result
        .as_ref()
        .is_err_and(|e| e.to_string() != UNRESOLVED_AFTER_KILL)
    {
        unrecorded_stop(directory);
    }
    result
}

/// The schedule persists each step before it signals. When it cannot, as on
/// a full disk, the owned processes still end (#269): the interrupt, the
/// grace, then the kill, with no record. Ownership comes from the inherited
/// marker, as the schedule's own inventory does.
fn unrecorded_stop(directory: &Path) {
    let mut cache = owned_processes::InventoryCache::default();
    let mut survivors = || -> Vec<owned_processes::ProcessId> {
        Ownership::load(directory)
            .and_then(|mut ownership| ownership.inventory(&mut cache))
            .map(|processes| {
                processes
                    .into_iter()
                    .filter(|p| p.alive())
                    .map(|p| p.identity)
                    .collect()
            })
            .unwrap_or_default()
    };
    let started = Instant::now();
    for (signal, at) in [(libc::SIGINT, 0), (libc::SIGKILL, GRACE_NS)] {
        loop {
            let alive = survivors();
            if alive.is_empty() {
                return;
            }
            if started.elapsed() >= Duration::from_nanos(at) {
                for id in &alive {
                    let _ = owned_processes::signal(id, signal);
                }
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}

fn scheduled_cleanup(
    mut child: Option<&mut Child>,
    directory: &Path,
    journal: &mut Journal,
    reason: &str,
    role: &str,
) -> Result<()> {
    let _lock = ownership_lock(directory)?;
    let mut ownership = Ownership::load(directory)?;
    let mut inventory_cache = owned_processes::InventoryCache::default();
    let mut state: CleanupState = if directory.join("cleanup.json").exists() {
        serde_json::from_reader(File::open(directory.join("cleanup.json"))?)?
    } else {
        let start_ns = monotonic_ns()?;
        CleanupState {
            start_ns,
            term_at_ns: start_ns + GRACE_NS,
            kill_at_ns: start_ns + GRACE_NS + TERM_NS,
            nominal_kill_at_ns: start_ns + GRACE_NS + TERM_NS,
            term_dispatched_ns: None,
            kill_dispatched_ns: None,
            graceful_claimed: false,
            term_claimed: false,
            kill_claimed: false,
            complete: false,
        }
    };
    if state.complete {
        return Ok(());
    }
    journal.record(
        "cleanup_begin",
        serde_json::json!({"reason":reason,"grace_ms":GRACE_NS / 1_000_000,"term_ms":TERM_NS / 1_000_000,"schedule":state}),
    )?;
    if !state.graceful_claimed {
        // Persist the single graceful attempt before signalling. If this process
        // dies in that interval, recovery records uncertainty instead of doubling it.
        state.graceful_claimed = true;
        state.save(directory)?;
        if let Some(launcher) = ownership.launcher.clone() {
            // Every surviving owned process gets each graceful signal at once,
            // the launcher first (#129). The intent and return records name
            // the launcher, the one identity recovery can rely on.
            let mut targets = vec![launcher.clone()];
            targets.extend(
                ownership
                    .inventory(&mut inventory_cache)?
                    .iter()
                    .filter(|p| p.alive() && p.identity.pid != launcher.pid)
                    .map(|p| p.identity.clone()),
            );
            for signal in graceful_signals(role) {
                let intent = if *signal == libc::SIGHUP {
                    "hangup_signal_intent"
                } else {
                    "graceful_signal_intent"
                };
                journal.record(intent, &launcher)?;
                for target in &targets {
                    dispatch(target, *signal, journal)?;
                }
                journal.record("graceful_signal_returned", &launcher)?;
            }
        }
        // The full grace period begins after the graceful attempt, never before
        // journal/dispatch overhead. Takeover reuses these persisted deadlines.
        state.start_ns = monotonic_ns()?;
        state.term_at_ns = state.start_ns + GRACE_NS;
        state.kill_at_ns = state.term_at_ns + TERM_NS;
        state.nominal_kill_at_ns = state.kill_at_ns;
        state.save(directory)?;
        journal.record("shutdown_schedule", &state)?;
    } else {
        journal.record("cleanup_takeover", &state)?;
    }
    let mut kill_targets = BTreeSet::new();
    let mut empty_observed = false;
    loop {
        if let Some(child) = child.as_mut() {
            let _ = child.try_wait()?;
        }
        let processes = ownership.inventory(&mut inventory_cache)?;
        ownership.save(directory)?;
        journal.record("process_inventory", &processes)?;
        let survivors: Vec<_> = processes.iter().filter(|p| p.alive()).collect();
        if survivors.is_empty() {
            // A second fresh snapshot catches a final child born while the first
            // PID list was sampled and its parent was exiting.
            if !empty_observed {
                empty_observed = true;
                thread::sleep(Duration::from_millis(25));
                continue;
            }
            state.complete = true;
            state.save(directory)?;
            journal.record("cleanup_complete", serde_json::json!({"elapsed_ns":monotonic_ns()? - state.start_ns,"unresolved_pids":[]}))?;
            return Ok(());
        }
        empty_observed = false;
        let now = monotonic_ns()?;
        if state.term_dispatched_ns.is_some() && now >= state.kill_at_ns {
            // SIGKILL dispatch is not synchronous process teardown. Retain the
            // original observation deadline across authority takeover, and keep
            // discovering children born while the first PID list was sampled.
            if state
                .kill_dispatched_ns
                .is_some_and(|dispatched| now.saturating_sub(dispatched) >= 2_000_000_000)
            {
                journal.record("unresolved_owned_processes", &survivors)?;
                journal.retain_event(Event::StopEscalated {
                    phase: StopPhase::Unresolved,
                });
                return Err(UNRESOLVED_AFTER_KILL.into());
            }
            if !state.kill_claimed {
                state.kill_claimed = true;
                state.save(directory)?;
                journal.record(
                    "kill_escalation",
                    serde_json::json!({"deadline_ns":state.kill_at_ns,"processes":survivors}),
                )?;
                journal.retain_event(Event::StopEscalated {
                    phase: StopPhase::Kill,
                });
            }
            for process in survivors {
                let id = &process.identity;
                dispatch_kill(id, &mut kill_targets, |id| {
                    dispatch(id, libc::SIGKILL, journal)
                })?;
            }
            if state.kill_dispatched_ns.is_none() {
                state.kill_dispatched_ns = Some(monotonic_ns()?);
                state.save(directory)?;
                journal.record("kill_observation_started", &state)?;
            }
        } else if state.term_dispatched_ns.is_none() && now >= state.term_at_ns {
            state.term_claimed = true;
            state.save(directory)?;
            journal.record(
                "term_escalation",
                serde_json::json!({"deadline_ns":state.term_at_ns,"processes":survivors}),
            )?;
            journal.retain_event(Event::StopEscalated {
                phase: StopPhase::Terminate,
            });
            for process in survivors {
                dispatch(&process.identity, libc::SIGTERM, journal)?;
            }
            // Preserve the full terminate wait after the actual TERM dispatch,
            // even when process enumeration or scheduling made it later than
            // planned. Recovery resumes this persisted deadline instead of
            // restarting it.
            let dispatched_ns = monotonic_ns()?;
            state.term_dispatched_ns = Some(dispatched_ns);
            state.kill_at_ns = dispatched_ns + TERM_NS;
            state.save(directory)?;
            journal.record("term_interval_started", &state)?;
        }
        let remaining = if let Some(dispatched) = state.kill_dispatched_ns {
            (dispatched + 2_000_000_000).saturating_sub(now)
        } else if now < state.term_at_ns {
            state.term_at_ns - now
        } else {
            state.kill_at_ns.saturating_sub(now)
        };
        thread::sleep(Duration::from_nanos(remaining.clamp(1_000_000, 25_000_000)));
    }
}

/// Independent cleanup authority. No inherited worker token: it cannot select itself.
/// Its ownership pipe closes if the guardian dies, including simultaneous supervisor loss.
pub fn reaper(spec_path: &Path, directory: &Path) -> Result<()> {
    let spec: LaunchSpec = serde_json::from_reader(File::open(spec_path)?)?;
    spec.validate()?;
    let mut journal = Journal::new(
        &directory.join("reaper.jsonl"),
        spec.identity.clone(),
        "reaper",
    )?;
    journal.output = output(io::sink());
    journal.record(
        "reaper_started",
        owned_processes::identity(std::process::id() as i32),
    )?;
    // Acknowledge readiness before the guardian can start the launcher.
    io::stdout().write_all(b"true\n")?;
    io::stdout().flush()?;
    let owner = input::<Control>(BufReader::new(io::stdin()), None, mpsc::channel().0);
    let mut inventory_cache = owned_processes::InventoryCache::default();
    let mut observed = None;
    loop {
        if !matches!(owner.try_recv(), Err(TryRecvError::Empty)) {
            break;
        }
        {
            let _lock = ownership_lock(directory)?;
            let mut ownership = Ownership::load(directory)?;
            let previous = ownership.known.clone();
            let processes = ownership.inventory(&mut inventory_cache)?;
            if ownership.known != previous {
                ownership.save(directory)?;
            }
            // Keep the discovery cadence and stable identities while avoiding an
            // unbounded stream of identical snapshots over an idle run's lifetime.
            let encoded = serde_json::to_vec(&processes)?;
            if observed.as_ref() != Some(&encoded) {
                journal.record("process_inventory", &processes)?;
                observed = Some(encoded);
            }
        }
        thread::sleep(Duration::from_millis(25));
    }
    // This survives loss of both protocol processes. The original journal is the
    // source for unresolved requests; malformed/truncated final records stay raw.
    // A completed cleanup is the guardian's own: nothing is pending after it,
    // so the Ok path drains nothing and the scan (seconds for a long session's
    // journal, #219) is for a guardian lost mid-run only.
    // shortcut: a guardian lost after a long session still pays the full scan,
    // upgrade to an incremental pending set when that stop exceeds its budget.
    let settled = fs::read(directory.join("cleanup.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<CleanupState>(&bytes).ok())
        .is_some_and(|state| state.complete);
    let mut pending = BTreeSet::new();
    if !settled && let Ok(records) = fs::read_to_string(directory.join("guardian.jsonl")) {
        for line in records.lines() {
            if let Ok(record) = serde_json::from_str::<serde_json::Value>(line) {
                if record["kind"] == "request" || record["kind"] == "reset_request" {
                    if let Some(id) = record["value"]["request_id"].as_str() {
                        pending.insert(id.to_owned());
                    }
                } else if record["kind"] == "event"
                    && record["value"]["event"]["type"] == "generation_advanced"
                {
                    // Recover the last accepted handoff, not the initial launch
                    // identity, when a guardian dies during reset confirmation.
                    if let Ok(identity) =
                        serde_json::from_value(record["value"]["event"]["identity"].clone())
                    {
                        journal.identity = identity;
                    }
                } else if record["kind"] == "event"
                    && matches!(
                        record["value"]["event"]["type"].as_str(),
                        Some("completed" | "rejected")
                    )
                    && let Some(id) = record["value"]["event"]["request_id"].as_str()
                {
                    pending.remove(id);
                }
            }
        }
    }
    journal.retain_event(Event::Invalidated {
        identity: journal.identity.clone(),
        reason: "guardian ownership pipe closed".into(),
    });
    for request_id in pending {
        journal.retain_event(Event::Completed {
            request_id,
            outcome: Outcome::Failure,
            detail: serde_json::json!("guardian lost; operation state unknown"),
            fatal: true,
        });
    }
    cleanup(
        None,
        directory,
        &mut journal,
        "guardian ownership pipe closed",
        &spec.role,
    )?;
    journal.file.sync_all()?;
    Ok(())
}

pub fn guardian(spec_path: &Path, directory: &Path) -> Result<()> {
    // Read private launch data before creating any worker. The persisted launch
    // is redacted and exists only for identity/provenance and the cleanup watcher.
    let mut owner_reader = BufReader::new(io::stdin());
    let private =
        read_frame(&mut owner_reader)?.ok_or("owner lost before private launch transfer")?;
    let spec: LaunchSpec = serde_json::from_slice(&private)?;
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
    let (wake, woken) = mpsc::channel();
    let owner = input::<Control>(owner_reader, None, wake.clone());
    let mut watcher = Command::new(std::env::current_exe()?)
        .arg("reaper")
        .arg(spec_path)
        .arg(directory)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(File::create(directory.join("reaper.stderr"))?)
        .spawn()?;
    let watcher_lease = watcher
        .stdin
        .take()
        .ok_or("missing reaper ownership pipe")?;
    let ready = input::<bool>(
        BufReader::new(watcher.stdout.take().ok_or("missing reaper readiness")?),
        None,
        mpsc::channel().0,
    );
    if !matches!(
        ready.recv_timeout(Duration::from_secs(2)),
        Ok(Input::Message(true))
    ) {
        return Err("cleanup watcher failed readiness; launcher not started".into());
    }
    journal.record(
        "reaper_ready",
        owned_processes::identity(watcher.id() as i32),
    )?;
    if spec.launch.is_some() {
        return guardian_launch(spec, directory, journal, owner, watcher, watcher_lease);
    }
    let ownership_guard = ownership_lock(directory)?;
    let mut ownership = Ownership::load(directory)?;
    let mut command = Command::new(&spec.executable);
    command
        .args(&spec.args)
        .current_dir(&spec.cwd)
        .env_clear()
        .envs(&spec.environment)
        .env(owned_processes::MARKER, &ownership.marker)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: only async-signal-safe libc calls run after fork; no allocation or locks.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::signal(libc::SIGTERM, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    ownership.launcher = owned_processes::identity(child.id() as i32);
    if let Some(launcher) = &ownership.launcher {
        ownership.known.insert(launcher.pid, launcher.clone());
    }
    ownership.save(directory)?;
    drop(ownership_guard);
    let mut stderr = Captured {
        reader: child.stderr.take().ok_or("missing worker stderr")?,
        capture: Some(Capture::new(directory, "stderr", &spec, child.id())?),
    };
    let (stderr_done, stderr_finished) = mpsc::channel();
    thread::spawn(move || {
        if let Err(error) = io::copy(&mut stderr, &mut io::sink()) {
            eprintln!("stderr capture: {error}");
        }
        drop(stderr);
        let _ = stderr_done.send(());
    });
    let to_worker = output(child.stdin.take().ok_or("missing worker input")?);
    let worker = input::<WorkerMessage>(
        BufReader::new(child.stdout.take().ok_or("missing worker output")?),
        Some(Capture::new(directory, "stdout", &spec, child.id())?),
        wake,
    );
    let role = spec.role.clone();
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
        journal.record("launcher_identity", &ownership.launcher)?;
        loop {
            if watcher.try_wait()?.is_some() {
                return Err("independent cleanup watcher exited".into());
            }
            let expired = session.expired();
            if !expired.is_empty() {
                for event in expired {
                    journal.event(event)?;
                }
                return Err("request timeout; state unknown".into());
            }
            match owner.try_recv() {
                Ok(Input::Message(Control::Stop)) => return Ok("requested stop".into()),
                // The notice is for the reset coordinator; a supervisor has no program beside a world.
                Ok(Input::Message(Control::ProgramStopped)) => {}
                Ok(Input::Message(Control::AdvanceGeneration)) => {
                    for event in session.advance_generation()? {
                        journal.event(event)?;
                    }
                    return Ok("generation advanced; explicit replacement required".into());
                }
                Ok(Input::Message(Control::ResetGeneration(request))) => {
                    match session.reset_generation(&request) {
                        Err(reason) => journal.event(Event::Rejected {
                            request_id: request.request_id,
                            reason,
                        })?,
                        Ok(events) => {
                            journal.identity = session.identity.clone();
                            for event in events {
                                journal.event(event)?;
                            }
                            journal.record("reset_request", &request)?;
                            to_worker
                                .try_send(encode(&Control::ResetGeneration(request))?)
                                .map_err(|_| "worker input saturated or disconnected")?;
                        }
                    }
                }
                Ok(Input::Message(Control::Request(request))) => match session.request(&request) {
                    Err(reason) => journal.event(Event::Rejected {
                        request_id: request.request_id,
                        reason,
                    })?,
                    Ok(()) => {
                        journal.record("request", journaled(&request))?;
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
                    if let WorkerMessage::Heartbeat { stamp }
                    | WorkerMessage::Ack { stamp, .. }
                    | WorkerMessage::Complete { stamp, .. }
                    | WorkerMessage::Log { stamp, .. } = &message
                    {
                        journal.simulation_ns = stamp.simulation_ns;
                    }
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
            // Woken by the next owner or worker frame; the checks above run at least every 5 ms.
            let _ = woken.recv_timeout(Duration::from_millis(5));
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
    let cleanup_result = cleanup(Some(&mut child), directory, &mut journal, &reason, &role);
    drop(watcher_lease);
    let _ = watcher.wait()?;
    cleanup_result?;
    if let Some(status) = child.try_wait()? {
        journal.record(
            "worker_termination",
            serde_json::json!({
                "launcher":ownership.launcher,"code":status.code(),"signal":status.signal()
            }),
        )?;
    }
    let _ = stderr_finished.recv_timeout(Duration::from_millis(250));
    stopped(journal, directory, reason, result.is_ok())?;
    result.map(|_| ())
}

/// The guardian's last event: why the run stopped, and whether the stop was
/// clean, which an escalated cleanup is not.
fn stopped(mut journal: Journal, directory: &Path, reason: String, ok: bool) -> Result<()> {
    let cleanup_state: CleanupState =
        serde_json::from_reader(File::open(directory.join("cleanup.json"))?)?;
    let escalated = cleanup_state.term_claimed || cleanup_state.kill_claimed;
    journal.retain_event(Event::Stopped {
        reason: if escalated {
            format!("{reason}; owned shutdown required escalation")
        } else {
            reason
        },
        successful: ok && !escalated,
    });
    journal.file.sync_all()?;
    journal.output.finish();
    Ok(())
}

/// One process of a launch run, started by the guardian.
struct LaunchChild {
    name: String,
    child: Child,
    folder: PathBuf,
    shutdown: bool,
    exit: Option<i32>,
    ended_run: bool,
}

/// An exit code as launch reports it: the negative signal for a signalled process.
pub(crate) fn exit_code(status: std::process::ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| -status.signal().unwrap_or(0))
}

/// The exit record, complete when it appears: written beside and renamed.
pub(crate) fn write_exit(folder: &Path, code: i32) -> Result<()> {
    let temporary = folder.join("exit.pending");
    fs::write(
        &temporary,
        serde_json::json!({ "returncode": code }).to_string(),
    )?;
    fs::rename(temporary, folder.join("exit.json"))?;
    Ok(())
}

/// Copy one stream of a launch process to its own log and, line by line with
/// the `[name] ` prefix launch prints, to the run's merged stream.
fn tee(
    name: &str,
    source: impl Read + Send + 'static,
    mut own: File,
    merged: Arc<Mutex<File>>,
) -> thread::JoinHandle<()> {
    let prefix = format!("[{name}] ").into_bytes();
    thread::spawn(move || {
        let mut reader = BufReader::new(source);
        let mut line = Vec::new();
        // A line longer than 8 KiB continues as a new prefixed line.
        while (&mut reader)
            .take(8192)
            .read_until(b'\n', &mut line)
            .is_ok_and(|count| count > 0)
        {
            let _ = own.write_all(&line);
            if line.last() != Some(&b'\n') {
                line.push(b'\n');
            }
            let mut prefixed = prefix.clone();
            prefixed.extend_from_slice(&line);
            if let Ok(mut merged) = merged.lock() {
                let _ = merged.write_all(&prefixed);
            }
            line.clear();
        }
    })
}

/// Record every launch process that has exited since the last call. With
/// `may_end`, the first process whose exit is a shutdown ends the run, and the
/// result is true when it has just exited.
fn reap(processes: &mut [LaunchChild], journal: &mut Journal, may_end: bool) -> Result<bool> {
    let mut ending = !may_end || processes.iter().any(|p| p.ended_run);
    let mut triggered = false;
    for process in processes.iter_mut().filter(|p| p.exit.is_none()) {
        if let Some(status) = process.child.try_wait()? {
            let code = exit_code(status);
            process.exit = Some(code);
            write_exit(&process.folder, code)?;
            journal.record(
                "launch_process_exit",
                serde_json::json!({"name":process.name,"code":code}),
            )?;
            if process.shutdown && !ending {
                process.ended_run = true;
                ending = true;
                triggered = true;
            }
        }
    }
    Ok(triggered)
}

/// The launch kind (#130): the guardian starts every process of the
/// description in order, with no Python between it and them and no protocol
/// on their output. The record is the supervisor folder's parent: each
/// process has `processes/<name>/stdout.log`, `stderr.log` and `exit.json`,
/// the run has the merged `stdout.log` and, once every process has exited,
/// `exit.json`. A process whose exit is a shutdown stops the others on the
/// one schedule. The run waits for the owner's stop like a program run.
fn guardian_launch(
    mut spec: LaunchSpec,
    directory: &Path,
    mut journal: Journal,
    owner: Receiver<Input<Control>>,
    mut watcher: Child,
    watcher_lease: process::ChildStdin,
) -> Result<()> {
    let description = spec
        .launch
        .take()
        .ok_or("launch kind without a description")?;
    let record = directory
        .parent()
        .ok_or("supervisor folder without a record")?;
    let merged = Arc::new(Mutex::new(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(record.join("stdout.log"))?,
    ));
    // A handler for the exit of any process makes every exit a shutdown.
    let any_exit = !description.event_handlers.is_empty();
    let role = spec.role.clone();
    let mut session = Session::new(
        spec.identity.clone(),
        spec.role.clone(),
        spec.required_operations.clone(),
        spec.runtime_lock_sha256.clone(),
    );
    let mut processes: Vec<LaunchChild> = Vec::new();
    let mut streams = Vec::new();
    let mut finished = false;
    let mut finish = |processes: &mut [LaunchChild]| -> Result<()> {
        if finished || processes.iter().any(|p| p.exit.is_none()) {
            return Ok(());
        }
        finished = true;
        let ended = processes.iter().find(|p| p.ended_run);
        let code = ended
            .and_then(|p| p.exit)
            .or_else(|| processes.iter().filter_map(|p| p.exit).find(|c| *c != 0))
            .unwrap_or(0);
        write_exit(record, code)
    };
    let result = (|| -> Result<String> {
        {
            let _guard = ownership_lock(directory)?;
            let mut ownership = Ownership::load(directory)?;
            for process in &description.processes {
                let folder = record.join("processes").join(&process.name);
                fs::create_dir_all(&folder)?;
                let mut command = Command::new(&process.argv[0]);
                command
                    .args(&process.argv[1..])
                    .current_dir(process.cwd.as_deref().map_or(spec.cwd.as_path(), Path::new))
                    .env_clear()
                    .envs(&spec.environment)
                    .envs(process.environment.iter().map(|(k, v)| (k, v)))
                    .env(owned_processes::MARKER, &ownership.marker)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                // SAFETY: only async-signal-safe libc calls run after fork.
                unsafe {
                    command.pre_exec(|| {
                        libc::signal(libc::SIGINT, libc::SIG_DFL);
                        libc::signal(libc::SIGTERM, libc::SIG_DFL);
                        Ok(())
                    });
                }
                let mut child = command.spawn()?;
                if let Some(identity) = owned_processes::identity(child.id() as i32) {
                    // The first process stands in for the launcher, the
                    // identity the graceful step and recovery name.
                    ownership.launcher.get_or_insert_with(|| identity.clone());
                    ownership.known.insert(identity.pid, identity);
                }
                ownership.save(directory)?;
                journal.record(
                    "launch_process_started",
                    serde_json::json!({"name":process.name,"pid":child.id()}),
                )?;
                for (stream, source) in [
                    (
                        "stdout.log",
                        Box::new(child.stdout.take().ok_or("missing process stdout")?)
                            as Box<dyn Read + Send>,
                    ),
                    (
                        "stderr.log",
                        Box::new(child.stderr.take().ok_or("missing process stderr")?),
                    ),
                ] {
                    let own = OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(folder.join(stream))?;
                    streams.push(tee(&process.name, source, own, merged.clone()));
                }
                processes.push(LaunchChild {
                    name: process.name.clone(),
                    child,
                    folder,
                    shutdown: any_exit || process.on_exit.is_some(),
                    exit: None,
                    ended_run: false,
                });
            }
        }
        let group = std::process::id();
        journal.event(Event::Started {
            guardian_pid: group,
            worker_pid: processes[0].child.id(),
            process_group: group,
        })?;
        loop {
            if watcher.try_wait()?.is_some() {
                return Err("independent cleanup watcher exited".into());
            }
            match owner.try_recv() {
                Ok(Input::Message(Control::Stop)) => return Ok("requested stop".into()),
                // The notice is for the reset coordinator; a supervisor has no program beside a world.
                Ok(Input::Message(Control::ProgramStopped)) => {}
                Ok(Input::Message(Control::AdvanceGeneration)) => {
                    for event in session.advance_generation()? {
                        journal.event(event)?;
                    }
                    return Ok("generation advanced; explicit replacement required".into());
                }
                Ok(Input::Message(
                    Control::Request(request) | Control::ResetGeneration(request),
                )) => journal.event(Event::Rejected {
                    request_id: request.request_id,
                    reason: "a launch run takes no requests".into(),
                })?,
                Ok(Input::End(reason)) => return Err(format!("owner lost: {reason}").into()),
                Err(TryRecvError::Disconnected) => return Err("owner reader disconnected".into()),
                Err(TryRecvError::Empty) => {}
            }
            if reap(&mut processes, &mut journal, true)? {
                cleanup(
                    None,
                    directory,
                    &mut journal,
                    "launch process exit shutdown",
                    &role,
                )?;
                reap(&mut processes, &mut journal, false)?;
            }
            finish(&mut processes)?;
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
    let cleanup_result = cleanup(None, directory, &mut journal, &reason, &role);
    drop(watcher_lease);
    let _ = watcher.wait()?;
    reap(&mut processes, &mut journal, false)?;
    finish(&mut processes)?;
    cleanup_result?;
    // The streams end once every owned writer has gone.
    let deadline = Instant::now() + Duration::from_millis(250);
    while streams.iter().any(|s| !s.is_finished()) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    stopped(journal, directory, reason, result.is_ok())?;
    result.map(|_| ())
}

pub fn supervise(spec_path: &Path, directory: &Path) -> Result<()> {
    let spec: LaunchSpec = serde_json::from_reader(File::open(spec_path)?)?;
    supervise_launch(spec, directory)
}

pub fn supervise_private(directory: &Path) -> Result<()> {
    let mut reader = BufReader::new(io::stdin());
    let frame = read_frame(&mut reader)?.ok_or("owner lost before private launch")?;
    let spec: LaunchSpec = serde_json::from_slice(&frame)?;
    supervise_input(spec, directory, reader)
}

pub(crate) fn supervise_launch(spec: LaunchSpec, directory: &Path) -> Result<()> {
    supervise_input(spec, directory, BufReader::new(io::stdin()))
}

fn supervise_input(
    spec: LaunchSpec,
    directory: &Path,
    reader: impl BufRead + Send + 'static,
) -> Result<()> {
    spec.validate()?;
    let private_launch = encode(&spec)?;
    fs::DirBuilder::new().mode(0o700).create(directory)?; // Refuse to overwrite earlier evidence.
    let directory = fs::canonicalize(directory)?;
    diagnostics::metadata(&directory, &spec)?;
    let spec_path = directory.join("launch.json");
    serde_json::to_writer_pretty(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&spec_path)?,
        &diagnostics::public_launch(&spec),
    )?;
    let mut journal = Journal::new(
        &directory.join("supervisor.jsonl"),
        spec.identity.clone(),
        "supervisor",
    )?;
    Ownership::new()?.save(&directory)?;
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
    to_guardian
        .as_ref()
        .unwrap()
        .try_send(private_launch)
        .map_err(|_| "private launch transfer disconnected")?;
    let (wake, woken) = mpsc::channel();
    let guardian = input::<EventEnvelope>(
        BufReader::new(child.stdout.take().ok_or("missing guardian output")?),
        None,
        wake.clone(),
    );
    let owner = input::<Control>(reader, None, wake);
    let mut pending = BTreeSet::new();
    let mut stop_at = None;
    let mut completed = None;
    let mut last_request = 0;
    let result = (|| -> Result<()> {
        loop {
            match owner.try_recv() {
                Ok(Input::Message(command)) if to_guardian.is_some() => {
                    if let Control::Request(request) | Control::ResetGeneration(request) = &command
                    {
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
                    // guardian.jsonl keeps each exchange event in full; a second
                    // copy here doubled the bridge journals at ~120 exchanges/s (#362).
                    if !matches!(
                        envelope.event,
                        Event::Acknowledged { .. }
                            | Event::Completed { .. }
                            | Event::Rejected { .. }
                    ) {
                        journal.record("guardian_observation", journaled_event(&envelope))?;
                    }
                    journal.simulation_ns = envelope.stamp.simulation_ns;
                    let event = envelope.event;
                    match &event {
                        Event::Completed { request_id, .. }
                        | Event::Rejected { request_id, .. } => {
                            pending.remove(request_id);
                        }
                        Event::GenerationAdvanced { identity, .. } => {
                            journal.identity = identity.clone()
                        }
                        Event::Stopped { successful, reason } => {
                            completed = Some((*successful, reason.clone()))
                        }
                        _ => {}
                    }
                    journal.event(event)?;
                }
                // A guardian that stopped unsuccessfully names its own reason,
                // so the owner's output says why, not "guardian lost" (#249).
                Ok(Input::End(reason)) => {
                    return match completed {
                        Some((true, _)) => Ok(()),
                        Some((false, stopped)) => Err(stopped.into()),
                        None => Err(format!("guardian lost: {reason}").into()),
                    };
                }
                Err(TryRecvError::Disconnected) => {
                    return Err("guardian output disconnected".into());
                }
                Err(TryRecvError::Empty) => {}
            }
            // The schedule, the two second kill observation and a margin.
            if stop_at.is_some_and(|start| start.elapsed() > Duration::from_secs(14)) {
                return Err("guardian shutdown deadline exceeded".into());
            }
            // Woken by the next owner or guardian frame; the checks above run at least every 5 ms.
            let _ = woken.recv_timeout(Duration::from_millis(5));
        }
    })();
    to_guardian.take();
    if let Err(error) = &result {
        journal.retain_event(Event::Invalidated {
            identity: journal.identity.clone(),
            reason: error.to_string(),
        });
        for request_id in pending {
            journal.retain_event(Event::Completed {
                request_id,
                outcome: Outcome::Failure,
                detail: serde_json::json!(error.to_string()),
                fatal: true,
            });
        }
    }
    let cleanup_result = cleanup(
        Some(&mut child),
        &directory,
        &mut journal,
        "supervisor final cleanup",
        &spec.role,
    );
    cleanup_result?;
    child.wait()?;
    journal.file.sync_all()?;
    journal.output.finish();
    result
}

#[cfg(test)]
mod kill_retry_tests {
    use super::*;

    #[test]
    fn kill_retries_a_noop_for_the_same_birth_after_exec() {
        let mut targets = BTreeSet::new();
        let mut attempts = vec![];
        // The first native dispatch lost its audit-version race with exec. The
        // next fresh inventory has the same birth and a newer exec version.
        for (version, dispatched) in [(1, false), (2, true), (3, true)] {
            let id = owned_processes::ProcessId {
                pid: 10,
                birth: 20,
                version,
            };
            dispatch_kill(&id, &mut targets, |current| {
                attempts.push(current.version);
                Ok(dispatched)
            })
            .unwrap();
        }
        assert_eq!(
            attempts,
            [1, 2],
            "an undispatched birth must stay retryable"
        );
    }

    #[test]
    fn kill_keeps_a_failed_attempt_retryable() {
        let id = owned_processes::ProcessId {
            pid: 10,
            birth: 20,
            version: 1,
        };
        let mut targets = BTreeSet::new();
        assert!(
            dispatch_kill(&id, &mut targets, |_| Err("diagnostic unavailable".into())).is_err()
        );
        assert!(
            targets.is_empty(),
            "a failed attempt must not suppress a later retry"
        );
        let mut retried = false;
        dispatch_kill(&id, &mut targets, |_| {
            retried = true;
            Ok(true)
        })
        .unwrap();
        assert!(retried);
        assert!(targets.contains(&(id.pid, id.birth)));
    }
}

#[cfg(test)]
mod journal_tests {
    use super::*;

    #[test]
    fn a_large_request_payload_is_journaled_as_its_size() {
        let request = |arguments| Request {
            request_id: "1".into(),
            identity: Identity {
                context_id: "c".into(),
                context_generation: 1,
                run: None,
            },
            operation: "overlay".into(),
            arguments,
            timeout_ms: 2000,
        };
        let small = serde_json::json!({"slot": 1});
        assert_eq!(journaled(&request(small.clone()))["arguments"], small);
        let large = serde_json::json!({"scan": vec![[0.5_f64, 0.5]; 200], "odom": []});
        let row = journaled(&request(large));
        assert_eq!(row["arguments"]["summary"]["items"], 2);
        assert!(row["arguments"]["summary"]["bytes"].as_u64().unwrap() > 512);
        assert_eq!(row["request_id"], "1");
        let image = serde_json::json!({"mapping": "image", "stamp_ns": 9, "data": vec![0; 300]});
        let clock = serde_json::json!({"mapping": "clock", "stamp_ns": 8, "data": {}});
        let packets = serde_json::json!([image, clock]);
        let exchange = Request {
            operation: "exchange".into(),
            ..request(serde_json::json!({"version": 1, "packets": packets.clone()}))
        };
        let logged = &journaled(&exchange)["arguments"];
        assert_eq!(logged["version"], 1);
        assert_eq!(
            logged["packets"],
            serde_json::json!({"count": 2, "bytes": packets.to_string().len(), "image_stamps": [9]}),
            "bridge packets become a summary with the image stamps (#364)"
        );
    }

    #[test]
    fn a_completed_exchange_is_journaled_without_its_packets() {
        let envelope = EventEnvelope {
            stamp: Stamp {
                identity: Identity {
                    context_id: "c".into(),
                    context_generation: 1,
                    run: None,
                },
                origin: "guardian".into(),
                observed_ns: 5,
                simulation_ns: None,
            },
            event: Event::Completed {
                request_id: "4".into(),
                outcome: Outcome::Success,
                detail: serde_json::json!({"packets": [{"mapping": "joints", "data": vec![0.1; 90]}],
                    "state": "connected"}),
                fatal: false,
            },
        };
        let row = journaled_event(&envelope);
        let detail = &row["event"]["detail"];
        assert_eq!(detail["state"], "connected");
        assert_eq!(detail["packets"]["count"], 1);
        assert_eq!(detail["packets"]["image_stamps"], serde_json::json!([]));
        serde_json::from_value::<EventEnvelope>(row).unwrap();
    }

    #[test]
    fn a_scene_feed_event_is_journaled_as_a_summary_without_points() {
        let feed = serde_json::json!({"topic": "/scan", "type": "sensor_msgs/msg/LaserScan",
            "stamp_ns": 7, "ranges": vec![1.5_f64; 360]});
        let envelope = EventEnvelope {
            stamp: Stamp {
                identity: Identity {
                    context_id: "c".into(),
                    context_generation: 1,
                    run: None,
                },
                origin: "ros_observer".into(),
                observed_ns: 5,
                simulation_ns: None,
            },
            event: Event::SceneFeed { feed: feed.clone() },
        };
        let row = journaled_event(&envelope);
        let logged = &row["event"]["feed"];
        assert_eq!(row["event"]["type"], "scene_feed");
        assert_eq!(logged["topic"], "/scan");
        assert_eq!(logged["stamp_ns"], 7);
        assert_eq!(logged["summary"]["items"], 360);
        assert_eq!(logged["summary"]["bytes"], feed.to_string().len());
        assert!(logged.get("ranges").is_none());
        // The evidence checker reads every event row back as an envelope.
        serde_json::from_value::<EventEnvelope>(row).unwrap();
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    /// A diagnostics write error must not end the pipe it records (#370).
    #[test]
    fn a_capture_write_error_does_not_end_the_read() {
        let directory = std::env::temp_dir().join(format!("rosm-capture-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let spec: LaunchSpec = serde_json::from_value(serde_json::json!({
            "identity": {"context_id":"c","context_generation":1,"run":{"id":"r","generation":1}},
            "role": "bridge_harmonic", "required_operations": ["exchange"],
            "executable": "/bin/true", "args": [], "cwd": "/", "environment": {},
            "runtime_lock_sha256": "a".repeat(64), "closure": "ros"
        }))
        .unwrap();
        let capture = Capture::new(&directory, "stdout", &spec, process::id()).unwrap();
        // The status file can no longer be saved: every snapshot fails with ENOENT.
        fs::remove_dir_all(&directory).unwrap();
        let mut reader = BufReader::new(Captured {
            reader: io::Cursor::new(b"{\"a\":1}\n{\"b\":2}\n".to_vec()),
            capture: Some(capture),
        });
        assert_eq!(read_frame(&mut reader).unwrap().unwrap(), b"{\"a\":1}\n");
        assert_eq!(read_frame(&mut reader).unwrap().unwrap(), b"{\"b\":2}\n");
        assert_eq!(read_frame(&mut reader).unwrap(), None);
    }
}
