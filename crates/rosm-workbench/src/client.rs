//! Bounded public supervisor client, shared by native presentation and its driver.
use rosm_runtime::protocol::{Event, EventEnvelope, Identity, read_frame};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
pub type Result<T> = std::result::Result<T, String>;
#[derive(Debug)]
pub enum RequestError {
    Capacity,
    Unavailable(String),
}
impl std::fmt::Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Capacity => f.write_str("pending request capacity reached"),
            Self::Unavailable(error) => f.write_str(error),
        }
    }
}
impl From<String> for RequestError {
    fn from(error: String) -> Self {
        Self::Unavailable(error)
    }
}
pub struct Client {
    child: Option<Child>,
    input: Option<ChildStdin>,
    events: Receiver<Result<EventEnvelope>>,
    pub identity: Option<Identity>,
    sequence: u64,
    pub pending: BTreeMap<String, String>,
    pub live: bool,
    stopping: bool,
    started: BTreeMap<String, std::time::Instant>,
    pub timings: std::collections::VecDeque<Value>,
}
impl Client {
    pub fn spawn(binary: &Path, mode: &str, selection: &Path, evidence: &Path) -> Result<Self> {
        Self::spawn_with_repository(binary, mode, selection, &[], evidence, None)
    }
    /// `<binary> <mode> <selection> <inputs...> <evidence>`: the evidence
    /// folder is the last argument of every mode.
    pub fn spawn_with_repository(
        binary: &Path,
        mode: &str,
        selection: &Path,
        inputs: &[&Path],
        evidence: &Path,
        repository: Option<&Path>,
    ) -> Result<Self> {
        let repository = repository
            .map(|root| rosm_runtime::assets::RuntimeAssets::resolve(Some(root)))
            .transpose()
            .map_err(|e| e.to_string())?;
        let stderr = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(evidence.with_extension("stderr.log"))
            .map_err(|e| e.to_string())?;
        let mut command = Command::new(binary);
        if let Some(assets) = repository {
            command.env("ROSM_REPOSITORY", assets.root());
        }
        let mut child = command
            .args([mode])
            .arg(selection)
            .args(inputs)
            .arg(evidence)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .map_err(|e| e.to_string())?;
        let input = child.stdin.take();
        let output = child.stdout.take().ok_or("supervisor stdout absent")?;
        let (tx, events) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                match read_frame(&mut reader) {
                    Ok(Some(bytes)) => {
                        let event = serde_json::from_slice::<EventEnvelope>(&bytes)
                            .map_err(|e| format!("invalid supervisor event: {e}"));
                        let bad = event.is_err();
                        if tx.send(event).is_err() || bad {
                            return;
                        }
                    }
                    Ok(None) => return,
                    Err(error) => {
                        let _ = tx.send(Err(error.to_string()));
                        return;
                    }
                }
            }
        });
        Ok(Self {
            child: Some(child),
            input,
            events,
            identity: None,
            sequence: 0,
            pending: BTreeMap::new(),
            live: false,
            stopping: false,
            started: BTreeMap::new(),
            timings: std::collections::VecDeque::new(),
        })
    }
    pub fn request(&mut self, operation: &str, arguments: Value) -> Result<()> {
        self.request_tracked(operation, arguments)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    pub fn request_tracked(
        &mut self,
        operation: &str,
        arguments: Value,
    ) -> std::result::Result<String, RequestError> {
        if !self.live {
            return Err(RequestError::Unavailable(
                "worker is not ready; no operation sent".into(),
            ));
        }
        if self.pending.len() >= 32 {
            return Err(RequestError::Capacity);
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| RequestError::Unavailable("request sequence exhausted".into()))?;
        let id = self.sequence.to_string();
        self.write(json!({"type":"request","identity":self.identity,"request_id":id,"operation":operation,"arguments":arguments,"timeout_ms":60_000}))?;
        self.started.insert(id.clone(), std::time::Instant::now());
        self.pending.insert(id.clone(), operation.into());
        Ok(id)
    }
    fn write(&mut self, value: Value) -> Result<()> {
        let input = self.input.as_mut().ok_or("owner lease closed")?;
        writeln!(input, "{value}")
            .and_then(|_| input.flush())
            .map_err(|e| e.to_string())
    }
    pub fn stop(&mut self) -> Result<()> {
        self.live = false;
        self.stopping = true;
        self.write(json!({"type":"stop"}))
    }
    /// The notice that the window's program beside the simulation ended
    /// (#193); nothing is sent to a coordinator that is not live.
    pub fn program_stopped(&mut self) -> Result<()> {
        if !self.live {
            return Ok(());
        }
        self.write(json!({"type":"program_stopped"}))
    }
    pub fn is_stopping(&self) -> bool {
        self.stopping
    }
    pub fn poll(&mut self) -> Result<Vec<(EventEnvelope, Option<String>)>> {
        let mut result = Vec::new();
        for _ in 0..64 {
            match self.events.try_recv() {
                Ok(event) => {
                    let envelope = event?;
                    let mut operation = None;
                    match &envelope.event {
                        Event::Ready { hello } if !self.stopping => {
                            self.identity = Some(hello.identity.clone());
                            self.live = true;
                        }
                        Event::Completed { request_id, .. }
                        | Event::Rejected { request_id, .. } => {
                            operation = self.pending.remove(request_id);
                            if let Some(started) = self.started.remove(request_id) {
                                self.timings.push_back(json!({"identity":envelope.stamp.identity,"operation":operation,"request_to_completion_ms":started.elapsed().as_secs_f64()*1000.}));
                                if self.timings.len() > 120 {
                                    self.timings.pop_front();
                                }
                            }
                        }
                        Event::Invalidated { .. } => {
                            self.live = false;
                        }
                        Event::Stopped { .. } => {
                            self.live = false;
                            self.stopping = true;
                        }
                        _ => {}
                    }
                    result.push((envelope, operation));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.live = false;
                    self.stopping = true;
                    break;
                }
            }
        }
        Ok(result)
    }
    /// The exit code of a child `exited` saw end, `None` for a signal.
    pub fn exit_code(&mut self) -> Option<i32> {
        self.child.as_mut()?.try_wait().ok()??.code()
    }
    pub fn exited(&mut self) -> Result<bool> {
        self.child
            .as_mut()
            .ok_or("child already reaped")?
            .try_wait()
            .map(|s| s.is_some())
            .map_err(|e| e.to_string())
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.input.take();
        if let Some(mut child) = self.child.take() {
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
pub fn read_json(path: &Path) -> Result<Value> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > 1024 * 1024 {
        return Err("configuration exceeds 1 MiB".into());
    }
    serde_json::from_reader(f).map_err(|e| e.to_string())
}
