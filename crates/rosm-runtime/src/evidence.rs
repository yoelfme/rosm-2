//! Evidence integrity precedes bounded semantic analysis. Neither submitted
//! outcomes nor a scoped case pass establish aggregate release qualification.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Calibration,
    Validation,
    Feasibility,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportedResult {
    Pass,
    Partial,
    Fail,
    Blocked,
    Inconclusive,
    NotTested,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Gate {
    G1,
    G2,
    G3,
    G4,
    G5,
    G6,
    G7,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Adaptation {
    Unchanged,
    Adapted,
    NotYetAssessed,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "applicability", rename_all = "snake_case", deny_unknown_fields)]
pub enum Applicable<T> {
    Required { value: T },
    NotApplicable { reason: String },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub revision: String,
    pub artifact_sha256: String,
    pub lock_sha256: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub profile_id: String,
    pub profile_sha256: String,
    pub lock_sha256: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    pub revision: String,
    pub sha256: String,
    pub approved_at: String,
    pub reviewer: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub os: String,
    pub arch: String,
    pub cpu: String,
    pub memory_bytes: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub host_id: String,
    pub os: String,
    pub rmw: String,
    pub network_profile: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    pub started_at: String,
    pub finished_at: String,
    pub clock: String,
    pub seed: Applicable<u64>,
    pub commands_artifact: String,
    pub environment_artifact: String,
    pub process_inventory_artifact: String,
    pub exit_statuses_artifact: String,
    pub planned_duration_s: f64,
    pub observed_duration_s: f64,
    pub exclusions: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Uncertainty {
    pub method: String,
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricOutcome {
    Pass,
    Fail,
    Inconclusive,
    Blocked,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Metric {
    pub id: String,
    pub unit: String,
    pub sample_unit: String,
    pub count: u64,
    pub estimate: f64,
    pub uncertainty: Applicable<Uncertainty>,
    pub registered_threshold: Applicable<Bounds>,
    pub outcome: MetricOutcome,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub path: String,
    pub sha256: String,
    pub media_type: String,
    pub bytes: u64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Analysis {
    pub revision: String,
    pub sha256: String,
    pub command: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub reviewer: String,
    pub decision: ReviewDecision,
    pub comment_url: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u16,
    pub evidence_id: String,
    pub gate_id: Gate,
    pub case_id: String,
    pub trial_id: String,
    pub stage: Stage,
    pub claim_scope: String,
    pub adaptation: Adaptation,
    pub adaptation_details: Vec<String>,
    pub result: ReportedResult,
    pub result_reason: String,
    pub candidate: Candidate,
    pub reference: Applicable<Reference>,
    pub registration: Applicable<Registration>,
    pub host: Host,
    pub peer: Applicable<Peer>,
    pub execution: Execution,
    pub metrics: Vec<Metric>,
    pub artifacts: Vec<Artifact>,
    pub analysis: Analysis,
    pub review: Review,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supervision_artifact: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub schema_version: u16,
    pub required_cases: BTreeSet<String>,
    pub manifests: Vec<Artifact>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Evaluation {
    pub schema_version: u16,
    pub integrity: String,
    pub gate_result: String,
    pub reasons: Vec<String>,
    pub evidence_ids: Vec<String>,
    pub analyzer: crate::supervision_evidence::Analyzer,
    pub cases: Vec<crate::supervision_evidence::CaseResult>,
}

fn nonempty(value: &str) -> Result<()> {
    if value.trim().is_empty() {
        Err("empty required field".into())
    } else {
        Ok(())
    }
}

fn hash(value: &str) -> Result<()> {
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        Err("invalid SHA-256".into())
    } else {
        Ok(())
    }
}

fn applicability<T>(value: &Applicable<T>) -> Result<()> {
    if let Applicable::NotApplicable { reason } = value {
        nonempty(reason)?;
    }
    Ok(())
}

fn bounded_path(root: &Path, relative: &str) -> Result<PathBuf> {
    if relative.is_empty()
        || Path::new(relative)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("artifact path must be relative and confined to its evidence directory".into());
    }
    let root = fs::canonicalize(root)?;
    let resolved = fs::canonicalize(root.join(relative))?;
    if !resolved.starts_with(&root) || !resolved.is_file() {
        return Err("artifact escapes evidence root or is not a file".into());
    }
    Ok(resolved)
}

pub fn digest_file(path: &Path) -> Result<String> {
    let mut input = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn check_artifact(root: &Path, artifact: &Artifact) -> Result<PathBuf> {
    hash(&artifact.sha256)?;
    nonempty(&artifact.media_type)?;
    let path = bounded_path(root, &artifact.path)?;
    if fs::metadata(&path)?.len() != artifact.bytes || digest_file(&path)? != artifact.sha256 {
        return Err(format!("artifact changed: {}", artifact.path).into());
    }
    Ok(path)
}

impl Manifest {
    fn validate(&self, root: &Path) -> Result<()> {
        if self.schema_version != 1 {
            return Err("unsupported manifest schema".into());
        }
        for value in [
            &self.evidence_id,
            &self.case_id,
            &self.trial_id,
            &self.claim_scope,
            &self.result_reason,
            &self.candidate.revision,
            &self.host.os,
            &self.host.arch,
            &self.host.cpu,
            &self.analysis.revision,
            &self.analysis.command,
            &self.execution.started_at,
            &self.execution.finished_at,
            &self.execution.clock,
        ] {
            nonempty(value)?;
        }
        for digest in [
            &self.candidate.artifact_sha256,
            &self.candidate.lock_sha256,
            &self.analysis.sha256,
        ] {
            hash(digest)?;
        }
        if self.host.memory_bytes == 0
            || self.execution.planned_duration_s <= 0.0
            || self.execution.observed_duration_s <= 0.0
        {
            return Err("missing host or execution measurements".into());
        }
        applicability(&self.reference)?;
        applicability(&self.peer)?;
        applicability(&self.registration)?;
        applicability(&self.execution.seed)?;
        if matches!(self.gate_id, Gate::G3) && !matches!(self.peer, Applicable::Required { .. }) {
            return Err("G3 requires independent peer identity".into());
        }
        if matches!(self.gate_id, Gate::G4) {
            if !matches!(self.reference, Applicable::Required { .. }) {
                return Err("G4 requires reference identity".into());
            }
            if matches!(self.stage, Stage::Validation)
                && !matches!(self.registration, Applicable::Required { .. })
            {
                return Err("G4 validation requires approved registration".into());
            }
        }
        if let Applicable::Required { value } = &self.reference {
            nonempty(&value.profile_id)?;
            hash(&value.profile_sha256)?;
            hash(&value.lock_sha256)?;
        }
        if let Applicable::Required { value } = &self.registration {
            nonempty(&value.revision)?;
            hash(&value.sha256)?;
            nonempty(&value.reviewer)?;
            nonempty(&value.approved_at)?;
        }
        let mut paths = BTreeSet::new();
        for artifact in &self.artifacts {
            if !paths.insert(artifact.path.as_str()) {
                return Err("duplicate artifact path".into());
            }
            check_artifact(root, artifact)?;
        }
        for path in [
            &self.execution.commands_artifact,
            &self.execution.environment_artifact,
            &self.execution.process_inventory_artifact,
            &self.execution.exit_statuses_artifact,
        ] {
            if !paths.contains(path.as_str()) {
                return Err(format!("unindexed required artifact: {path}").into());
            }
        }
        if let Applicable::Required { value } = &self.peer {
            nonempty(&value.host_id)?;
            nonempty(&value.os)?;
            nonempty(&value.rmw)?;
            if !paths.contains(value.network_profile.as_str()) {
                return Err("unindexed peer network configuration".into());
            }
        }
        if matches!(self.adaptation, Adaptation::Adapted) && self.adaptation_details.is_empty() {
            return Err("adaptation details missing".into());
        }
        if matches!(self.review.decision, ReviewDecision::Approved) {
            nonempty(&self.review.reviewer)?;
            nonempty(&self.review.comment_url)?;
        }
        let mut metric_ids = BTreeSet::new();
        for metric in &self.metrics {
            nonempty(&metric.id)?;
            nonempty(&metric.unit)?;
            nonempty(&metric.sample_unit)?;
            if metric.count == 0 || !metric_ids.insert(&metric.id) {
                return Err("zero samples or duplicate metric".into());
            }
            applicability(&metric.uncertainty)?;
            applicability(&metric.registered_threshold)?;
            if let Applicable::Required { value } = &metric.uncertainty {
                nonempty(&value.method)?;
                if value.lower > value.upper {
                    return Err("invalid uncertainty interval".into());
                }
            }
            if let Applicable::Required { value } = &metric.registered_threshold
                && value.lower > value.upper
            {
                return Err("invalid registered interval".into());
            }
            if matches!(self.stage, Stage::Validation)
                && matches!(self.gate_id, Gate::G4)
                && (!matches!(metric.uncertainty, Applicable::Required { .. })
                    || !matches!(metric.registered_threshold, Applicable::Required { .. }))
            {
                return Err("validation metric lacks registered threshold/uncertainty".into());
            }
        }
        Ok(())
    }
}

pub fn evaluate(path: &Path) -> Evaluation {
    let mut report = Evaluation {
        schema_version: 1,
        integrity: "blocked".into(),
        gate_result: "blocked".into(),
        reasons: vec![],
        evidence_ids: vec![],
        analyzer: crate::supervision_evidence::analyzer(),
        cases: vec![],
    };
    let result = (|| -> Result<()> {
        let index: Index = serde_json::from_reader(File::open(path)?)?;
        if index.schema_version != 1
            || index.required_cases.is_empty()
            || index.manifests.is_empty()
        {
            return Err("unsupported or incomplete evidence index".into());
        }
        let root = path.parent().unwrap_or(Path::new("."));
        let mut ids = BTreeSet::new();
        let mut trials = BTreeSet::new();
        let mut cases = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for artifact in &index.manifests {
            if !paths.insert(&artifact.path) {
                return Err("duplicate manifest path".into());
            }
            let manifest_path = check_artifact(root, artifact)?;
            let manifest: Manifest = serde_json::from_reader(File::open(&manifest_path)?)?;
            manifest.validate(manifest_path.parent().ok_or("manifest has no parent")?)?;
            if !ids.insert(manifest.evidence_id.clone())
                || !trials.insert((manifest.case_id.clone(), manifest.trial_id.clone()))
            {
                return Err("duplicate evidence or case/trial identity".into());
            }
            cases.insert(manifest.case_id.clone());
            report.cases.push(crate::supervision_evidence::evaluate(
                manifest_path.parent().unwrap(),
                &manifest,
            ));
            report.evidence_ids.push(manifest.evidence_id);
            if !matches!(manifest.result, ReportedResult::Pass) {
                report.reasons.push(format!(
                    "{} reports {:?}",
                    manifest.case_id, manifest.result
                ));
            }
        }
        if !index.required_cases.is_subset(&cases) {
            return Err("missing required case evidence".into());
        }
        report.integrity = "valid".into();
        // Case-level deterministic checks remain separate from frozen statistical
        // registration and the fixed G1–G7 release matrix.
        report.reasons.push("Scoped case results do not qualify C15/G7 or G1–G7: complete release coverage and aggregate qualification remain absent".into());
        Ok(())
    })();
    if let Err(error) = result {
        report.reasons.push(error.to_string());
        for case in &mut report.cases {
            case.outcome = "blocked".into();
        }
    }
    report
}

pub fn evaluate_file(path: &Path) -> Result<()> {
    let report = evaluate(path);
    serde_json::to_writer_pretty(io::stdout(), &report)?;
    println!();
    eprintln!(
        "Analyzer {} SHA-256 {}",
        report.analyzer.revision, report.analyzer.sha256
    );
    for case in &report.cases {
        eprintln!("{} [{}]: {}", case.case_id, case.evidence_id, case.outcome);
        for check in &case.checks {
            eprintln!(
                "  {} {}: {} [{}]",
                check.outcome,
                check.rule,
                check.explanation,
                check.artifacts.join(", ")
            );
        }
    }
    for reason in &report.reasons {
        eprintln!("{reason}");
    }
    Err("gate blocked; see evaluation reasons".into())
}
