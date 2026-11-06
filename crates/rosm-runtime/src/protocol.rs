use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead};
use std::time::{Duration, Instant};

pub const PROTOCOL_MAJOR: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 64 * 1024;
pub const QUEUE_CAPACITY: usize = 64;
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(3);
/// Roles whose native imports are cold before Hello (#224): they get
/// `STARTUP_BUDGET` instead of `HEALTH_TIMEOUT` until Hello arrives.
pub const STARTUP_ROLES: [&str; 4] = [
    "ros_observer",
    "harmonic",
    "bridge_ros",
    "workspace_operation",
];
pub const STARTUP_BUDGET: Duration = Duration::from_secs(12);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RunIdentity {
    pub id: String,
    pub generation: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub context_id: String,
    pub context_generation: u64,
    pub run: Option<RunIdentity>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub major: u16,
    pub minor: u16,
    pub role: String,
    pub identity: Identity,
    pub operations: BTreeSet<String>,
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp {
    pub identity: Identity,
    pub origin: String,
    /// Nanoseconds on the worker's monotonic clock, not a cross-process total ordering.
    pub observed_ns: u64,
    pub simulation_ns: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub request_id: String,
    pub identity: Identity,
    pub operation: String,
    pub arguments: Value,
    pub timeout_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    Failure,
    Cancelled,
    TimedOut,
}

/// One `/rosout` message the observer received (#154): the message's own
/// stamp, the logger name, the ROS level word and the text. `dropped`
/// counts the messages skipped before it by the observer's rate cap.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RosLog {
    pub stamp_ns: u64,
    pub node: String,
    pub severity: String,
    pub text: String,
    pub dropped: u64,
}

fn fatal() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkerMessage {
    Hello(Hello),
    Heartbeat {
        stamp: Stamp,
    },
    Ack {
        request_id: String,
        stamp: Stamp,
    },
    Complete {
        request_id: String,
        stamp: Stamp,
        outcome: Outcome,
        detail: Value,
        /// A failure the worker did not survive (its state is unknown); a
        /// worker that keeps its state says `false` (#200). Absent means fatal.
        #[serde(default = "fatal")]
        fatal: bool,
    },
    Log {
        stamp: Stamp,
        log: RosLog,
    },
    /// One Scene overlay message from the observer (#354).
    SceneFeed {
        stamp: Stamp,
        feed: Value,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Request(Request),
    /// Only the reset coordinator may request this after prerequisite stops.
    ResetGeneration(Request),
    /// Epoch invalidation only. This is not a successful simulator reset.
    AdvanceGeneration,
    /// The window's notice that its program beside the simulation ended
    /// (#193); no completion follows.
    ProgramStopped,
    Stop,
}

/// The supervisor stop escalation step that has just been taken.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StopPhase {
    /// SIGTERM was sent after the graceful grace period expired.
    Terminate,
    /// SIGKILL was sent after the terminate wait expired.
    Kill,
    /// Owned processes were still present two seconds after SIGKILL.
    Unresolved,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Started {
        guardian_pid: u32,
        worker_pid: u32,
        process_group: u32,
    },
    Ready {
        hello: Hello,
    },
    GenerationAdvanced {
        request_id: String,
        identity: Identity,
    },
    Acknowledged {
        request_id: String,
    },
    Completed {
        request_id: String,
        outcome: Outcome,
        detail: Value,
        #[serde(default = "fatal")]
        fatal: bool,
    },
    Rejected {
        request_id: String,
        reason: String,
    },
    Invalidated {
        identity: Identity,
        reason: String,
    },
    Stale {
        request_id: Option<String>,
    },
    Diagnostic {
        reason: String,
    },
    /// Emitted once per phase while an owned stop escalates (#77).
    StopEscalated {
        phase: StopPhase,
    },
    Stopped {
        reason: String,
        successful: bool,
    },
    /// A `/rosout` message from the observer (#154).
    Log(RosLog),
    /// A compact LaserScan, Odometry or TF message for the Scene overlays
    /// (#354): its `topic`, `type` and the fields the overlay draws. A
    /// field, not a newtype: the feed's own `type` would clash with the
    /// event tag (#349).
    SceneFeed {
        feed: Value,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EventEnvelope {
    pub stamp: Stamp,
    pub event: Event,
}

pub struct Session {
    pub identity: Identity,
    role: String,
    runtime_lock: String,
    required: BTreeSet<String>,
    hello: Option<Hello>,
    pending: BTreeMap<String, Instant>,
    // A bounded session uses strictly increasing numeric request IDs: no unbounded replay set.
    last_request: u64,
    reset_pending: Option<String>,
    last_health: Instant,
    last_stamp: Option<u64>,
    pub live: bool,
}

impl Session {
    pub fn new(
        identity: Identity,
        role: String,
        required: BTreeSet<String>,
        runtime_lock: String,
    ) -> Self {
        Self {
            identity,
            role,
            runtime_lock,
            required,
            hello: None,
            pending: BTreeMap::new(),
            last_request: 0,
            reset_pending: None,
            last_health: Instant::now(),
            last_stamp: None,
            live: false,
        }
    }

    pub fn request(&mut self, request: &Request) -> Result<(), String> {
        if self.reset_pending.is_some() {
            return Err("reset confirmation pending".into());
        }
        let hello = self.hello.as_ref().ok_or("worker not ready")?;
        if !self.live || request.identity != self.identity {
            return Err("inactive or stale identity".into());
        }
        let number = request
            .request_id
            .parse::<u64>()
            .map_err(|_| "request_id must be a positive increasing integer string")?;
        if number <= self.last_request {
            return Err("request_id reused or out of order".into());
        }
        if !hello.operations.contains(&request.operation) {
            return Err("unsupported operation".into());
        }
        if !request.arguments.is_object() || !(1..=60_000).contains(&request.timeout_ms) {
            return Err("invalid arguments or timeout".into());
        }
        if self.pending.len() >= QUEUE_CAPACITY {
            return Err("pending request capacity exhausted".into());
        }
        self.pending.insert(
            request.request_id.clone(),
            Instant::now() + Duration::from_millis(request.timeout_ms),
        );
        self.last_request = number;
        Ok(())
    }

    pub fn reset_generation(&mut self, request: &Request) -> Result<Vec<Event>, String> {
        let mut next = self.identity.clone();
        let run = next.run.as_mut().ok_or("reset requires an owned run")?;
        run.generation = run
            .generation
            .checked_add(1)
            .ok_or("run generation exhausted")?;
        if self.role != "harmonic" || request.operation != "reset_world" || request.identity != next
        {
            return Err("reset must target exactly the next generation of this owned world".into());
        }
        let previous = self.identity.clone();
        self.identity = next.clone();
        let validation = self.request(request);
        self.identity = previous;
        validation?;
        let deadline = self.pending.remove(&request.request_id).unwrap();
        let mut events =
            self.invalidate("sanctioned reset: old run observations and commands invalidated");
        self.identity = next.clone();
        self.live = true;
        self.pending.insert(request.request_id.clone(), deadline);
        self.reset_pending = Some(request.request_id.clone());
        events.push(Event::GenerationAdvanced {
            request_id: request.request_id.clone(),
            identity: next,
        });
        Ok(events)
    }

    pub fn receive(&mut self, message: WorkerMessage) -> Result<Vec<Event>, String> {
        if let WorkerMessage::Hello(hello) = message {
            if self.hello.is_some()
                || hello.major != PROTOCOL_MAJOR
                || hello.role != self.role
                || hello.identity != self.identity
                || !self.required.is_subset(&hello.operations)
                || hello.dependencies.is_empty()
                || hello.dependencies.get("runtime_lock_sha256") != Some(&self.runtime_lock)
                || hello
                    .dependencies
                    .iter()
                    .any(|(k, v)| k.is_empty() || v.is_empty())
            {
                return Err("incompatible version, role, identity, capabilities or dependencies in handshake".into());
            }
            self.hello = Some(hello.clone());
            self.live = true;
            self.last_health = Instant::now();
            return Ok(vec![Event::Ready { hello }]);
        }
        if self.hello.is_none() || !self.live {
            return Err("message before handshake or after invalidation".into());
        }
        let (stamp, request_id) = match &message {
            WorkerMessage::Heartbeat { stamp }
            | WorkerMessage::Log { stamp, .. }
            | WorkerMessage::SceneFeed { stamp, .. } => (stamp, None),
            WorkerMessage::Ack { stamp, request_id }
            | WorkerMessage::Complete {
                stamp, request_id, ..
            } => (stamp, Some(request_id.clone())),
            WorkerMessage::Hello(_) => unreachable!(),
        };
        if stamp.identity != self.identity {
            return Ok(vec![Event::Stale { request_id }]);
        }
        if stamp.origin != self.role
            || self
                .last_stamp
                .is_some_and(|previous| stamp.observed_ns < previous)
        {
            return Err("invalid origin or backwards monotonic observation time".into());
        }
        self.last_stamp = Some(stamp.observed_ns);
        self.last_health = Instant::now();
        match message {
            WorkerMessage::Heartbeat { .. } => Ok(vec![]),
            WorkerMessage::Log { log, .. } => Ok(vec![Event::Log(log)]),
            WorkerMessage::SceneFeed { feed, .. } => Ok(vec![Event::SceneFeed { feed }]),
            WorkerMessage::Ack { request_id, .. } => {
                if !self.pending.contains_key(&request_id) {
                    return Ok(vec![Event::Stale {
                        request_id: Some(request_id),
                    }]);
                }
                Ok(vec![Event::Acknowledged { request_id }])
            }
            WorkerMessage::Complete {
                request_id,
                outcome,
                detail,
                fatal,
                ..
            } => {
                if self.pending.remove(&request_id).is_none() {
                    return Ok(vec![Event::Stale {
                        request_id: Some(request_id),
                    }]);
                }
                if self.reset_pending.as_ref() == Some(&request_id) {
                    self.reset_pending = None;
                }
                Ok(vec![Event::Completed {
                    request_id,
                    outcome,
                    detail,
                    fatal,
                }])
            }
            WorkerMessage::Hello(_) => unreachable!(),
        }
    }

    pub fn expired(&mut self) -> Vec<Event> {
        let now = Instant::now();
        let ids: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, deadline)| **deadline <= now)
            .map(|(id, _)| id.clone())
            .collect();
        ids.into_iter()
            .map(|id| {
                self.pending.remove(&id);
                Event::Completed {
                    request_id: id,
                    outcome: Outcome::TimedOut,
                    detail: Value::String(
                        "observed completion deadline exceeded; state is unknown".into(),
                    ),
                    fatal: true,
                }
            })
            .collect()
    }

    pub fn health_expired(&self) -> bool {
        // Selected native imports, payload validation and dynamic linking can be cold.
        // No Ready/capability claim is emitted until its real Hello arrives.
        let budget = if self.hello.is_none() && STARTUP_ROLES.contains(&self.role.as_str()) {
            STARTUP_BUDGET
        } else {
            HEALTH_TIMEOUT
        };
        self.last_health.elapsed() > budget
    }

    pub fn invalidate(&mut self, reason: &str) -> Vec<Event> {
        self.live = false;
        let mut events = vec![Event::Invalidated {
            identity: self.identity.clone(),
            reason: reason.into(),
        }];
        for (id, _) in std::mem::take(&mut self.pending) {
            events.push(Event::Completed {
                request_id: id,
                outcome: Outcome::Failure,
                detail: Value::String(reason.into()),
                fatal: true,
            });
        }
        events
    }

    pub fn advance_generation(&mut self) -> Result<Vec<Event>, String> {
        let mut next = self.identity.clone();
        if let Some(run) = next.run.as_mut() {
            run.generation = run
                .generation
                .checked_add(1)
                .ok_or("run generation exhausted")?;
        } else {
            next.context_generation = next
                .context_generation
                .checked_add(1)
                .ok_or("context generation exhausted")?;
        }
        let events = self.invalidate("generation advanced; previous observations are historical");
        self.identity = next;
        // This worker must be explicitly replaced with the new identity. Never auto-restart.
        Ok(events)
    }
}

/// Reads bounded newline-delimited JSON without allocating for an unbounded line.
pub fn read_frame(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut frame = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return if frame.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "incomplete control frame",
                ))
            };
        }
        let end = available.iter().position(|b| *b == b'\n').map(|i| i + 1);
        let count = end.unwrap_or(available.len());
        if frame.len() + count > MAX_FRAME_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "control frame exceeds 64 KiB",
            ));
        }
        frame.extend_from_slice(&available[..count]);
        reader.consume(count);
        if end.is_some() {
            return Ok(Some(frame));
        }
    }
}
