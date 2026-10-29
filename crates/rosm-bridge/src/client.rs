use crate::Result;
use rosm_runtime::{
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

/// The owner pipe is the sole lifetime lease; native children belong to the existing guardian.
pub(crate) struct Worker {
    child: Option<Child>,
    input: Option<ChildStdin>,
    events: Receiver<std::result::Result<EventEnvelope, String>>,
    identity: Identity,
    next: u64,
    cleanup_receipt: PathBuf,
}
impl Worker {
    pub fn start(binary: &Path, spec: LaunchSpec, directory: &Path) -> Result<Self> {
        fs::create_dir(directory)?;
        let launch = directory.join("launch.json");
        fs::write(&launch, serde_json::to_vec_pretty(&spec)?)?;
        let mut child = Command::new(binary)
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
            next: 0,
            cleanup_receipt: directory.join("supervision/cleanup.json"),
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if matches!(worker.event(deadline)?, Event::Ready { .. }) {
                return Ok(worker);
            }
        }
    }
    fn event(&mut self, deadline: Instant) -> Result<Event> {
        let result = self
            .events
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|e| e.to_string())??;
        match result.event {
            Event::Invalidated { reason, .. } | Event::Stopped { reason, .. } => {
                Err(format!("bridge worker invalidated: {reason}").into())
            }
            event => Ok(event),
        }
    }
    pub fn request(&mut self, operation: &str, arguments: Value) -> Result<Value> {
        self.request_timeout(
            operation,
            arguments,
            if self.next == 0 { 10000 } else { 2000 },
        )
    }
    fn request_timeout(
        &mut self,
        operation: &str,
        arguments: Value,
        timeout_ms: u64,
    ) -> Result<Value> {
        self.next += 1;
        let rid = self.next.to_string();
        let input = self.input.as_mut().ok_or("bridge worker closed")?;
        writeln!(
            input,
            "{}",
            json!({"type":"request","request_id":rid,"identity":self.identity,"operation":operation,"arguments":arguments,"timeout_ms":timeout_ms})
        )?;
        input.flush()?;
        let deadline = Instant::now() + Duration::from_millis(timeout_ms + 1000);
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
                        Err(format!("bridge {operation} failed: {detail}").into())
                    };
                }
                Event::Rejected { request_id, reason } if request_id == rid => {
                    return Err(reason.into());
                }
                _ => {}
            }
        }
    }
    pub fn stop(&mut self) -> Result<()> {
        if let Some(mut input) = self.input.take() {
            let _ = writeln!(input, "{{\"type\":\"stop\"}}");
            let _ = input.flush();
        }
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
                return Err("bridge cleanup deadline exceeded".into());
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
