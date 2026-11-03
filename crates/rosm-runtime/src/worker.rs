//! The owner side of one supervised worker: the supervisor process, its event
//! reader and the request and reply matching the bridge and scene share.
use crate::{
    protocol::{Event, EventEnvelope, Identity, Outcome, read_frame},
    supervision::LaunchSpec,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
/// How long the owner waits for Ready after starting the supervisor.
pub const READY_TIMEOUT: Duration = Duration::from_secs(10);

/// A request the worker answered with a failure completion. `detail` is the
/// worker's own detail, so an owner reads its fields (the bridge's `mapping`)
/// instead of parsing the message; the message keeps its form.
#[derive(Debug)]
pub struct RequestFailed {
    pub role: String,
    pub operation: String,
    pub detail: Value,
}
impl std::fmt::Display for RequestFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = &self.detail;
        // A missed deadline reads as its cause and its numbers (#258).
        if let (Some(timeout), Some(waited)) = (d["timeout_ms"].as_u64(), d["waited_ms"].as_u64()) {
            return write!(
                f,
                "{} {} did not complete in its {timeout} ms deadline (no answer after {waited} ms). \
                 The machine is possibly overloaded: stop other work or record fewer topics. \
                 {} (request {}, journal {})",
                self.role,
                self.operation,
                d["reason"].as_str().unwrap_or("state is unknown"),
                d["request_id"].as_str().unwrap_or("?"),
                d["journal"].as_str().unwrap_or("?"),
            );
        }
        write!(
            f,
            "{} {} failed: {}",
            self.role, self.operation, self.detail
        )
    }
}
impl std::error::Error for RequestFailed {}

/// The owner pipe is the sole lifetime lease; native children belong to the existing guardian.
pub struct Worker {
    child: Option<Child>,
    input: Option<ChildStdin>,
    events: Receiver<std::result::Result<EventEnvelope, String>>,
    identity: Identity,
    role: String,
    next: u64,
    live: bool,
    cleanup_receipt: PathBuf,
}
impl Worker {
    /// Starts `supervisor run <directory>/launch.json <directory>/supervision`
    /// and waits 10 s for Ready. `directory` must not exist yet; it receives
    /// the launch specification and the supervisor's stderr.
    pub fn start(supervisor: &Path, spec: LaunchSpec, directory: &Path) -> Result<Self> {
        spec.validate().map_err(|e| e.to_string())?;
        fs::create_dir(directory)?;
        let launch = directory.join("launch.json");
        fs::write(&launch, serde_json::to_vec_pretty(&spec)?)?;
        let mut child = Command::new(supervisor)
            .arg("run")
            .arg(launch)
            .arg(directory.join("supervision"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(directory.join("supervisor.stderr"))?)
            .spawn()?;
        let input = child.stdin.take();
        let output = child.stdout.take().ok_or("missing worker stdout")?;
        let (tx, events) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                let result = match read_frame(&mut reader) {
                    Ok(Some(bytes)) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
                    Ok(None) => Err("worker owner channel ended".into()),
                    Err(e) => Err(e.to_string()),
                };
                let end = result.is_err();
                if tx.send(result).is_err() || end {
                    break;
                }
            }
        });
        let mut worker = Self {
            child: Some(child),
            input,
            events,
            identity: spec.identity,
            role: spec.role,
            next: 0,
            live: true,
            cleanup_receipt: directory.join("supervision/cleanup.json"),
        };
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            if matches!(worker.event(deadline)?, Event::Ready { .. }) {
                return Ok(worker);
            }
        }
    }
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    /// Ends the owner's use of this worker: its input closes and every later
    /// request is refused. The guardian keeps the cleanup authority.
    pub fn end(&mut self) {
        self.live = false;
        self.input.take();
    }
    fn event(&mut self, deadline: Instant) -> Result<Event> {
        let received = self
            .events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|e| e.to_string())
            .and_then(|e| e);
        let event = match received {
            Ok(envelope) => envelope.event,
            Err(e) => {
                self.end();
                return Err(e.into());
            }
        };
        match event {
            Event::Invalidated { reason, .. } | Event::Stopped { reason, .. } => {
                self.end();
                Err(format!("{} worker invalidated: {reason}", self.role).into())
            }
            event => Ok(event),
        }
    }
    /// One request and its completion. The first request may take 10 s, the
    /// worker's native initialization; every later one 2 s.
    pub fn request(&mut self, operation: &str, arguments: Value) -> Result<Value> {
        if !self.live {
            return Err(format!("{} worker is not live", self.role).into());
        }
        let timeout_ms: u64 = if self.next == 0 { 10000 } else { 2000 };
        self.next += 1;
        let rid = self.next.to_string();
        let input = self.input.as_mut().ok_or("worker closed")?;
        writeln!(
            input,
            "{}",
            json!({"type":"request","request_id":rid,"identity":self.identity,"operation":operation,"arguments":arguments,"timeout_ms":timeout_ms})
        )?;
        input.flush()?;
        let sent = Instant::now();
        let deadline = sent + Duration::from_millis(timeout_ms + 1000);
        loop {
            match self.event(deadline)? {
                Event::Completed {
                    request_id,
                    outcome,
                    detail,
                    ..
                } if request_id == rid => {
                    return if outcome == Outcome::Success {
                        Ok(detail)
                    } else {
                        // A missed deadline names the request, its budget, the owner's wait
                        // and the journal that recorded it (#258), so the banner can be traced.
                        let detail = if outcome == Outcome::TimedOut {
                            json!({"reason":detail,"request_id":rid,"timeout_ms":timeout_ms,
                                "waited_ms":sent.elapsed().as_millis() as u64,
                                "journal":self.cleanup_receipt.with_file_name("supervisor.jsonl")})
                        } else {
                            detail
                        };
                        Err(Box::new(RequestFailed {
                            role: self.role.clone(),
                            operation: operation.into(),
                            detail,
                        }))
                    };
                }
                Event::Rejected { request_id, reason } if request_id == rid => {
                    return Err(reason.into());
                }
                _ => {}
            }
        }
    }
    /// Sends stop and waits 10 s for the supervisor to exit and for the
    /// reaper's cleanup receipt, the proof that every owned process ended.
    pub fn stop(&mut self) -> Result<()> {
        if let Some(mut input) = self.input.take() {
            let _ = writeln!(input, "{{\"type\":\"stop\"}}");
            let _ = input.flush();
        }
        self.live = false;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if self
                .child
                .as_mut()
                .ok_or("missing child")?
                .try_wait()?
                .is_some()
            {
                // The guardian/reaper outlives a killed supervisor. Only its atomic
                // receipt, written after two empty owned-process scans, proves cleanup.
                if fs::read(&self.cleanup_receipt)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                    .is_some_and(|receipt| receipt["complete"] == true)
                {
                    return Ok(());
                }
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "{} cleanup deadline exceeded; cleanup authority retains ownership",
                    self.role
                )
                .into());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.input.take();
        if let Some(mut child) = self.child.take() {
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
