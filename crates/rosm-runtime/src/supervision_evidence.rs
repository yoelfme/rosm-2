//! Deterministic, bounded supervision rules. These never qualify a release gate.
use crate::evidence::{Applicable, Manifest};
use crate::protocol::{Event, EventEnvelope, Identity, Outcome, Request, WorkerMessage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Deserialize, Serialize)]
pub struct Analyzer {
    pub revision: String,
    pub sha256: String,
    pub executable_sha256: String,
}
pub fn analyzer() -> Analyzer {
    Analyzer {
        revision: "supervision-v1".into(),
        sha256: format!(
            "{:x}",
            Sha256::digest(
                concat!(
                    include_str!("supervision_evidence.rs"),
                    include_str!("evidence.rs"),
                    include_str!("protocol.rs")
                )
                .as_bytes()
            )
        ),
        executable_sha256: std::env::current_exe()
            .ok()
            .and_then(|p| crate::evidence::digest_file(&p).ok())
            .unwrap_or_else(|| "unavailable".into()),
    }
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Check {
    pub rule: String,
    pub outcome: String,
    pub explanation: String,
    pub artifacts: Vec<String>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct CaseResult {
    pub evidence_id: String,
    pub case_id: String,
    pub outcome: String,
    pub checks: Vec<Check>,
}
impl CaseResult {
    fn check(
        &mut self,
        rule: &str,
        outcome: &str,
        explanation: impl Into<String>,
        artifacts: &[&str],
    ) {
        self.checks.push(Check {
            rule: rule.into(),
            outcome: outcome.into(),
            explanation: explanation.into(),
            artifacts: artifacts.iter().map(|s| (*s).into()).collect(),
        });
    }
}
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct ProcessId {
    pid: i32,
    birth: u64,
    version: u32,
}
impl ProcessId {
    fn valid(&self) -> bool {
        self.pid > 0 && self.birth > 0
    }
    fn same(&self, other: &Self) -> bool {
        self.pid == other.pid && self.birth == other.birth
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProcessObservation {
    identity: ProcessId,
    state: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observations {
    schema_version: u16,
    clock: String,
    host_session: String,
    started_ns: u64,
    trigger_ns: u64,
    finished_ns: u64,
    trigger: String,
    before: Vec<ProcessObservation>,
    after: Vec<ProcessObservation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ownership {
    marker: String,
    launcher: ProcessId,
    known: BTreeMap<String, ProcessId>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    schema_version: u16,
    ruleset: String,
    journal_artifact: String,
    worker_artifact: String,
    worker_capture: Applicable<String>,
    ownership_artifact: String,
    observations_artifact: String,
    identity: Identity,
    pending_requests: Applicable<Vec<String>>,
    external_processes: Applicable<Vec<ProcessId>>,
    stale_results: Applicable<Vec<String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signal {
    expected: ProcessId,
    actual: Option<ProcessId>,
    signal: i32,
    dispatched: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    monotonic_ns: u64,
    elapsed_ns: u64,
    kind: String,
    value: Value,
}

fn read(root: &Path, manifest: &Manifest, name: &str) -> Result<Vec<u8>> {
    let artifact = manifest
        .artifacts
        .iter()
        .find(|a| a.path == name)
        .ok_or_else(|| format!("unindexed supervision artifact: {name}"))?;
    let raw = fs::read(root.join(name))?;
    if raw.len() as u64 != artifact.bytes
        || format!("{:x}", Sha256::digest(&raw)) != artifact.sha256
    {
        return Err(format!("artifact changed while analyzing: {name}").into());
    }
    Ok(raw) // Confined paths were checked by manifest integrity.
}
fn load<T: serde::de::DeserializeOwned>(root: &Path, m: &Manifest, name: &str) -> Result<T> {
    Ok(serde_json::from_slice(&read(root, m, name)?)?)
}
fn applicable<T>(value: &Applicable<Vec<T>>) -> Result<()> {
    match value {
        Applicable::Required { value } if !value.is_empty() => Ok(()),
        Applicable::NotApplicable { reason } if !reason.trim().is_empty() => Ok(()),
        _ => Err("empty conditional coverage or non-applicability reason".into()),
    }
}
fn records(root: &Path, manifest: &Manifest, name: &str) -> Result<Vec<Record>> {
    let raw = read(root, manifest, name)?;
    if raw.is_empty() || !raw.ends_with(b"\n") {
        return Err("empty or truncated supervision journal".into());
    }
    raw.split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| Ok(serde_json::from_slice(line)?))
        .collect()
}
pub fn evaluate(root: &Path, manifest: &Manifest) -> CaseResult {
    let mut result = CaseResult {
        evidence_id: manifest.evidence_id.clone(),
        case_id: manifest.case_id.clone(),
        outcome: "blocked".into(),
        checks: vec![],
    };
    let Some(name) = &manifest.supervision_artifact else {
        result.check(
            "coverage",
            "blocked",
            "No registered case analyzer selected",
            &[],
        );
        return result;
    };
    if let Err(error) = analyze(root, manifest, name, &mut result) {
        result.check("evidence", "blocked", error.to_string(), &[name]);
    }
    result.outcome = if result.checks.iter().any(|c| c.outcome == "fail") {
        "fail"
    } else if result.checks.iter().any(|c| c.outcome == "blocked") {
        "blocked"
    } else {
        "pass"
    }
    .into();
    result
}
fn analyze(root: &Path, manifest: &Manifest, name: &str, result: &mut CaseResult) -> Result<()> {
    let case: Case = load(root, manifest, name)?;
    if case.schema_version != 1 || case.ruleset != "supervision-v1" {
        return Err("unsupported supervision schema or ruleset".into());
    }
    applicable(&case.pending_requests)?;
    applicable(&case.external_processes)?;
    applicable(&case.stale_results)?;
    let obs: Observations = load(root, manifest, &case.observations_artifact)?;
    if obs.schema_version != 1
        || obs.clock != "CLOCK_MONOTONIC"
        || obs.host_session.trim().is_empty()
        || !(obs.started_ns < obs.trigger_ns && obs.trigger_ns < obs.finished_ns)
        || !["normal_stop", "owner_loss"].contains(&obs.trigger.as_str())
    {
        return Err("unsupported, ambiguous clock or truncated observation interval".into());
    }
    let owned: Ownership = load(root, manifest, &case.ownership_artifact)?;
    if owned.marker.is_empty()
        || owned.known.is_empty()
        || !owned.launcher.valid()
        || !owned.known.values().any(|id| id.same(&owned.launcher))
    {
        return Err("incomplete owned process inventory".into());
    }
    let mut expected = owned.known.values().cloned().collect::<Vec<_>>();
    if let Applicable::Required { value } = &case.external_processes {
        expected.extend(value.clone());
    }
    for inventory in [&obs.before, &obs.after] {
        if inventory.len() != expected.len()
            || inventory.iter().any(|p| {
                !p.identity.valid()
                    || !["live", "Z", "absent"].contains(&p.state.as_str())
                    || !expected.iter().any(|id| id.same(&p.identity))
            })
        {
            return Err("incomplete or ambiguous owned/external inventory partition".into());
        }
    }
    if case.identity.context_id.trim().is_empty()
        || case.identity.context_generation == 0
        || case
            .identity
            .run
            .as_ref()
            .is_some_and(|run| run.id.trim().is_empty() || run.generation == 0)
    {
        return Err("ambiguous affected generation identity".into());
    }
    for (pid, id) in &owned.known {
        if !id.valid() || pid != &id.pid.to_string() {
            return Err("ambiguous process identity".into());
        }
        let before = obs
            .before
            .iter()
            .filter(|p| p.identity.same(id))
            .collect::<Vec<_>>();
        let after = obs
            .after
            .iter()
            .filter(|p| p.identity.same(id))
            .collect::<Vec<_>>();
        if before.len() != 1 || after.len() != 1 || before[0].state != "live" {
            return Err("missing or ambiguous before/after owned identity".into());
        }
        result.check(
            "owned_exit",
            if after[0].state == "absent" || after[0].state == "Z" {
                "pass"
            } else {
                "fail"
            },
            format!(
                "Owned PID {} birth {} final state {}",
                id.pid, id.birth, after[0].state
            ),
            &[&case.observations_artifact, &case.ownership_artifact],
        );
    }
    let rows = records(root, manifest, &case.journal_artifact)?;
    if rows.iter().filter(|r| r.kind == "journal_clock").count() != 1 {
        return Err("ambiguous journal clock headers".into());
    }
    let original_launcher: ProcessId =
        serde_json::from_value(one(&rows, "launcher_identity")?.value.clone())?;
    if !original_launcher.same(&owned.launcher) {
        return Err("original launcher identity contradicts ownership inventory".into());
    }
    let origin = rows
        .first()
        .filter(|r| r.kind == "journal_clock" && r.value["clock"] == "CLOCK_MONOTONIC")
        .and_then(|r| r.value["origin_ns"].as_u64())
        .ok_or("missing or ambiguous journal clock")?;
    let mut last = 0;
    for row in &rows {
        if row.monotonic_ns < last
            || row.monotonic_ns < obs.started_ns
            || row.monotonic_ns > obs.finished_ns
            || row.monotonic_ns.checked_sub(origin) != Some(row.elapsed_ns)
        {
            return Err("journal clock origin/order or interval mismatch".into());
        }
        last = row.monotonic_ns;
        if ![
            "journal_clock",
            "launcher_identity",
            "reaper_ready",
            "request",
            "event",
            "cleanup_begin",
            "graceful_signal_intent",
            "graceful_signal_returned",
            "shutdown_schedule",
            "process_inventory",
            "cleanup_complete",
            "signal_result",
            "term_escalation",
            "term_interval_started",
            "kill_escalation",
            "worker_exit",
            "worker_termination",
            "unresolved_owned_processes",
        ]
        .contains(&row.kind.as_str())
        {
            return Err(format!(
                "unsupported or incomplete journal observation: {}",
                row.kind
            )
            .into());
        }
    }
    if !rows.iter().any(|r| r.kind == "cleanup_complete") {
        return Err("missing cleanup completion observation".into());
    }
    result.check(
        "cleanup_observation",
        "pass",
        "Complete same-clock cleanup journal retained",
        &[&case.journal_artifact],
    );
    match &case.external_processes {
        Applicable::Required { value } => {
            for id in value {
                if !id.valid() || owned.known.values().any(|p| p.same(id)) {
                    return Err("external identity is ambiguous or owned".into());
                }
                let before = obs
                    .before
                    .iter()
                    .filter(|p| p.identity.same(id))
                    .collect::<Vec<_>>();
                let after = obs
                    .after
                    .iter()
                    .filter(|p| p.identity.same(id))
                    .collect::<Vec<_>>();
                if before.len() != 1 || after.len() != 1 || before[0].state != "live" {
                    return Err("missing external before/after identity".into());
                }
                result.check(
                    "external_survival",
                    if after[0].state == "live" {
                        "pass"
                    } else {
                        "fail"
                    },
                    format!(
                        "External PID {} birth {} final state {}",
                        id.pid, id.birth, after[0].state
                    ),
                    &[&case.observations_artifact],
                );
            }
        }
        Applicable::NotApplicable { reason } => {
            result.check("external_survival", "not_applicable", reason, &[name])
        }
    }
    for row in rows.iter().filter(|r| r.kind == "signal_result") {
        let signal: Signal = serde_json::from_value(row.value.clone())?;
        let authorized = owned.known.values().any(|id| id.same(&signal.expected));
        if !signal.expected.valid() || signal.dispatched != signal.actual.is_some() {
            return Err("ambiguous signal identity or dispatch".into());
        }
        let safe = authorized
            && signal
                .actual
                .as_ref()
                .is_none_or(|id| id.same(&signal.expected));
        result.check(
            "signal_ownership",
            if safe { "pass" } else { "fail" },
            format!(
                "Signal {} targets PID {} birth {} (dispatched: {})",
                signal.signal, signal.expected.pid, signal.expected.birth, signal.dispatched
            ),
            &[&case.journal_artifact, &case.ownership_artifact],
        );
    }
    timing_rules(&case, &obs, &owned, &rows, result)?;
    protocol_rules(root, manifest, &case, &obs, &rows, result)?;
    Ok(())
}

fn protocol_rules(
    root: &Path,
    manifest: &Manifest,
    case: &Case,
    obs: &Observations,
    rows: &[Record],
    result: &mut CaseResult,
) -> Result<()> {
    let raw = read(root, manifest, &case.worker_artifact)?;
    match &case.worker_capture {
        Applicable::Required { value } => {
            let status: Value = load(root, manifest, value)?;
            let file_name = Path::new(&case.worker_artifact)
                .file_name()
                .and_then(|v| v.to_str())
                .ok_or("invalid raw capture name")?;
            if status["schema_version"] != 1
                || status["stream"] != "stdout"
                || status["raw_file"] != file_name
                || status["source"]["identity"] != serde_json::to_value(&case.identity)?
                || status["clock"]["name"] != "CLOCK_MONOTONIC"
            {
                return Err("unsupported or ambiguous protocol capture provenance".into());
            }
            if status["eof"] != true
                || status["closed"] != true
                || status["bytes_retained"].as_u64() != Some(raw.len() as u64)
                || status["bytes_seen"].as_u64() != Some(raw.len() as u64)
                || status["bytes_dropped"].as_u64() != Some(0)
                || status["records_dropped"].as_u64() != Some(0)
            {
                return Err("truncated or dropped bounded protocol capture".into());
            }
        }
        Applicable::NotApplicable { reason } => {
            if reason.trim().is_empty() || rows.iter().any(|r| r.kind == "worker_termination") {
                return Err("bounded collector requires original capture status; legacy non-applicability is insufficient".into());
            }
        }
    }
    if !raw.is_empty() && !raw.ends_with(b"\n") {
        return Err("truncated worker protocol interval".into());
    }
    let messages = raw
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(serde_json::from_slice::<WorkerMessage>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut pending = BTreeMap::new();
    let mut at_trigger = std::collections::BTreeSet::new();
    let mut invalidated = false;
    let mut stopped = false;
    let mut stale = std::collections::BTreeSet::new();
    for row in rows {
        if row.kind == "request" {
            let request: Request = serde_json::from_value(row.value.clone())?;
            if request.identity != case.identity
                || pending
                    .insert(request.request_id.clone(), row.monotonic_ns)
                    .is_some()
            {
                return Err("ambiguous request identity".into());
            }
            if row.monotonic_ns < obs.trigger_ns {
                at_trigger.insert(request.request_id);
            }
        }
        if row.kind != "event" {
            continue;
        }
        let envelope: EventEnvelope = serde_json::from_value(row.value.clone())?;
        if envelope.stamp.origin != "guardian" {
            return Err(
                "unsupported authoritative event origin; takeover requires its own analyzer".into(),
            );
        }
        match envelope.event {
            Event::Invalidated { identity, .. } => {
                if identity != case.identity {
                    return Err("invalidation belongs to another generation".into());
                }
                invalidated = true;
            }
            Event::Acknowledged { request_id } => {
                if !pending.contains_key(&request_id) {
                    return Err("acknowledgment lacks original request observation".into());
                }
            }
            Event::Completed {
                request_id,
                outcome,
                detail,
                ..
            } => {
                if !pending.contains_key(&request_id) {
                    return Err("terminal result without original request".into());
                }
                let safe = envelope.stamp.identity == case.identity
                    && (!invalidated || outcome == Outcome::Failure);
                result.check(
                    "generation_result",
                    if safe { "pass" } else { "fail" },
                    format!("Request {request_id}: {outcome:?}; invalidated={invalidated}"),
                    &[&case.journal_artifact],
                );
                if outcome == Outcome::Success && safe {
                    let backed=messages.iter().any(|m| matches!(m,WorkerMessage::Complete {request_id: id, stamp, outcome: o,detail: d, ..} if id==&request_id && stamp.identity==case.identity && o==&outcome && d==&detail));
                    result.check("result_source",if backed {"pass"} else {"fail"},format!("Request {request_id} success must match an original response from the affected generation"),&[&case.worker_artifact,&case.journal_artifact]);
                }
                pending.remove(&request_id);
                if row.monotonic_ns < obs.trigger_ns {
                    at_trigger.remove(&request_id);
                }
            }
            Event::Stale {
                request_id: Some(id),
            } => {
                stale.insert(id);
            }
            Event::Stopped { successful, .. } => {
                if row.monotonic_ns < one(rows, "cleanup_complete")?.monotonic_ns {
                    return Err("terminal stop precedes verified cleanup".into());
                }
                stopped = true;
                if successful
                    && rows
                        .iter()
                        .any(|r| ["term_escalation", "kill_escalation"].contains(&r.kind.as_str()))
                {
                    result.check(
                        "escalation_status",
                        "fail",
                        "Escalated stop was reported successful",
                        &[&case.journal_artifact],
                    );
                }
            }
            _ => {}
        }
    }
    if !invalidated || !stopped {
        return Err(
            "missing generation invalidation or terminal stop; interval is incomplete".into(),
        );
    }
    let expected = match &case.pending_requests {
        Applicable::Required { value } => value.iter().cloned().collect(),
        Applicable::NotApplicable { reason } => {
            result.check(
                "pending_requests",
                "not_applicable",
                reason,
                &[&case.journal_artifact],
            );
            std::collections::BTreeSet::new()
        }
    };
    if at_trigger != expected {
        return Err("declared pending coverage differs from original request interval".into());
    }
    result.check(
        "pending_terminal",
        if pending.is_empty() { "pass" } else { "fail" },
        format!(
            "Unterminated requests: {:?}",
            pending.keys().collect::<Vec<_>>()
        ),
        &[&case.journal_artifact],
    );
    let stale_inputs = messages
        .iter()
        .filter_map(|m| match m {
            WorkerMessage::Complete {
                request_id, stamp, ..
            } if stamp.identity != case.identity => Some(request_id.clone()),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>();
    match &case.stale_results {
        Applicable::Required { value } => {
            let expected = value
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            if expected != stale_inputs {
                return Err("missing declared stale-generation injection".into());
            }
            result.check(
                "stale_rejected",
                if expected.is_subset(&stale) {
                    "pass"
                } else {
                    "fail"
                },
                "Every injected stale result has a rejection observation",
                &[&case.worker_artifact, &case.journal_artifact],
            );
        }
        Applicable::NotApplicable { reason } => {
            if !stale_inputs.is_empty() {
                return Err("stale results present despite non-applicability".into());
            }
            result.check(
                "stale_rejected",
                "not_applicable",
                reason,
                &[&case.worker_artifact],
            );
        }
    }
    Ok(())
}

fn number(value: &Value, key: &str) -> Result<u64> {
    value[key]
        .as_u64()
        .ok_or_else(|| format!("missing numeric observation: {key}").into())
}
fn one<'a>(rows: &'a [Record], kind: &str) -> Result<&'a Record> {
    let found = rows.iter().filter(|r| r.kind == kind).collect::<Vec<_>>();
    if found.len() != 1 {
        return Err(format!("missing or ambiguous {kind}").into());
    }
    Ok(found[0])
}
fn timing_rules(
    case: &Case,
    obs: &Observations,
    owned: &Ownership,
    rows: &[Record],
    result: &mut CaseResult,
) -> Result<()> {
    let refs = [
        case.journal_artifact.as_str(),
        case.observations_artifact.as_str(),
    ];
    let intent = one(rows, "graceful_signal_intent")?;
    let returned = one(rows, "graceful_signal_returned")?;
    let schedule = one(rows, "shutdown_schedule")?;
    let completion = one(rows, "cleanup_complete")?;
    let launcher: ProcessId = serde_json::from_value(intent.value.clone())?;
    if !launcher.same(&owned.launcher) {
        result.check(
            "graceful_launcher",
            "fail",
            "Graceful shutdown did not target the owned launcher",
            &refs,
        );
    }
    if !(obs.trigger_ns <= intent.monotonic_ns
        && intent.monotonic_ns <= returned.monotonic_ns
        && returned.monotonic_ns <= schedule.monotonic_ns
        && schedule.monotonic_ns <= completion.monotonic_ns)
    {
        return Err("incomplete or contradictory shutdown ordering".into());
    }
    let start = number(&schedule.value, "start_ns")?;
    let term = number(&schedule.value, "term_at_ns")?;
    let kill = number(&schedule.value, "kill_at_ns")?;
    let nominal = number(&schedule.value, "nominal_kill_at_ns")?;
    let policy = start >= returned.monotonic_ns
        && start <= schedule.monotonic_ns
        && term.checked_sub(start) == Some(5_000_000_000)
        && kill.checked_sub(term) == Some(5_000_000_000)
        && nominal == kill;
    result.check("shutdown_policy",if policy {"pass"} else {"fail"},format!("Grace start {start}; TERM {term}; nominal KILL {nominal}. Required intervals are exactly 5 s then 5 s; no slack."),&refs);
    result.check("detection_observation","pass",format!("Observed trigger to graceful intent: {} ns. Detection latency is reported, not compared to an invented release limit.",intent.monotonic_ns-obs.trigger_ns),&refs);
    let mut signals = vec![];
    for r in rows.iter().filter(|r| r.kind == "signal_result") {
        signals.push((r, serde_json::from_value::<Signal>(r.value.clone())?));
    }
    let graceful = signals
        .iter()
        .filter(|(_, s)| s.signal == 2)
        .collect::<Vec<_>>();
    // One graceful step reaches the launcher and every other owned survivor
    // at once (#129); each dispatch is bounded by the launcher's intent and
    // return records.
    if !graceful.iter().any(|(_, s)| s.expected.same(&launcher)) {
        return Err("missing graceful signal dispatch observation".into());
    }
    if graceful.iter().any(|(r, s)| {
        !owned.known.values().any(|known| known.same(&s.expected))
            || r.monotonic_ns < intent.monotonic_ns
            || r.monotonic_ns > returned.monotonic_ns
    }) {
        return Err("graceful dispatch not bounded by its intent and return".into());
    }
    let inventories = rows
        .iter()
        .filter(|r| r.kind == "process_inventory")
        .collect::<Vec<_>>();
    if inventories.len() < 2 {
        return Err("missing exit verification inventories".into());
    }
    let mut last_empty = None;
    let mut final_live = false;
    for r in inventories {
        let list = r.value.as_array().ok_or("invalid process inventory")?;
        let mut alive = false;
        for p in list {
            let id: ProcessId = serde_json::from_value(p["identity"].clone())?;
            let state = p["state"].as_str().ok_or("missing process state")?;
            if !id.valid() || !owned.known.values().any(|known| known.same(&id)) || state.is_empty()
            {
                return Err("ambiguous journal process inventory identity".into());
            }
            alive |= !state.starts_with('Z');
        }
        final_live = alive;
        if !alive {
            last_empty = Some(r.monotonic_ns);
        }
        if alive
            && r.monotonic_ns >= term
            && !rows
                .iter()
                .any(|e| e.kind == "term_escalation" && e.monotonic_ns <= r.monotonic_ns)
        {
            result.check(
                "term_deadline",
                "fail",
                "Owned processes observed live beyond TERM deadline before escalation",
                &refs,
            );
        }
    }
    if final_live {
        result.check(
            "owned_exit",
            "fail",
            "Final journal inventory still contains a live owned process",
            &refs,
        );
    }
    if last_empty.is_none() {
        return Err("no verified absent owned inventory".into());
    }
    if !completion.value["unresolved_pids"]
        .as_array()
        .is_some_and(|v| v.is_empty())
    {
        result.check(
            "unresolved_processes",
            "fail",
            "Cleanup reports unresolved owned PIDs",
            &refs,
        );
    }
    let terms = signals
        .iter()
        .filter(|(_, s)| s.signal == 15)
        .collect::<Vec<_>>();
    let kills = signals
        .iter()
        .filter(|(_, s)| s.signal == 9)
        .collect::<Vec<_>>();
    if terms.is_empty() && kills.is_empty() {
        if rows
            .iter()
            .any(|r| ["term_escalation", "kill_escalation"].contains(&r.kind.as_str()))
        {
            return Err("escalation lacks original dispatch observations".into());
        }
        result.check("normal_stop_bound",if last_empty.unwrap()<=term {"pass"} else {"blocked"},format!("Owned absence observed at {}; grace deadline {term}. Late observation cannot establish an earlier exit.",last_empty.unwrap()),&refs);
    } else {
        let escalation = one(rows, "term_escalation")?;
        if terms.is_empty() {
            return Err("KILL without TERM observations".into());
        }
        if number(&escalation.value, "deadline_ns")? != term {
            result.check(
                "term_deadline",
                "fail",
                "TERM used a different deadline",
                &refs,
            );
        }
        let earliest = terms.iter().map(|(r, _)| r.monotonic_ns).min().unwrap();
        result.check(
            "term_interval",
            if earliest < term || escalation.monotonic_ns < term {
                "fail"
            } else {
                "pass"
            },
            format!("TERM dispatch return {earliest}; required no earlier than {term}"),
            &refs,
        );
        let interval = one(rows, "term_interval_started")?;
        let dispatched = number(&interval.value, "term_dispatched_ns")?;
        let kill_at = number(&interval.value, "kill_at_ns")?;
        let actual_term = terms.iter().map(|(r, _)| r.monotonic_ns).max().unwrap();
        if dispatched < actual_term || kill_at.checked_sub(dispatched) != Some(5_000_000_000) {
            result.check(
                "kill_policy",
                "fail",
                "KILL deadline does not preserve 5 s after actual TERM dispatch",
                &refs,
            );
        }
        if !kills.is_empty() {
            let escalation = one(rows, "kill_escalation")?;
            let first = kills.iter().map(|(r, _)| r.monotonic_ns).min().unwrap();
            result.check(
                "kill_interval",
                if first < kill_at
                    || escalation.monotonic_ns < kill_at
                    || number(&escalation.value, "deadline_ns")? != kill_at
                {
                    "fail"
                } else {
                    "pass"
                },
                format!("KILL return {first}; required no earlier than {kill_at}"),
                &refs,
            );
        }
        // No scheduler/dispatch/observation margin is approved by this ruleset.
        // Report actual lateness; do not adopt the harness's nine-second watchdog.
        if escalation.monotonic_ns > term || actual_term > term || completion.monotonic_ns > nominal
        {
            result.check("escalation_timing_qualification","blocked",format!("Observed TERM lateness {} ns; completion relative to nominal KILL {} ns. No approved dispatch/observation allowance exists.",actual_term.saturating_sub(term),completion.monotonic_ns.saturating_sub(nominal)),&refs);
        }
    }
    Ok(())
}
