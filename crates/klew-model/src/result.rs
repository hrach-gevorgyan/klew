use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    diagnostic::ParseDiagnostic,
    edge::Edge,
    entity::Entity,
    finding::{Finding, Severity},
    ids::FileId,
    metrics::ProjectMetrics,
};

/// Semver. Breaking changes require a bump and a `DECISIONS.md` entry (D005).
pub const SCHEMA_VERSION: &str = "0.6.0";

/// The root of `audit.json` — a versioned public contract (`CONSTRAINTS.md` C9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditResult {
    pub schema_version: String,
    pub klew_version: String,
    /// Unix timestamp, UTC. The timezone is deliberately not recorded: the one
    /// that matters is the reader's, and the report renders it in local time
    /// from this value.
    pub generated_at: i64,
    /// Wall-clock milliseconds the run took.
    ///
    /// Stamped by the caller after `audit::run` returns, never measured inside
    /// it. The analysis must produce identical bytes for identical code, and a
    /// duration measured within it would put a number that changes on every
    /// run into every whole-report comparison in the suite.
    #[serde(default)]
    pub duration_ms: u64,
    /// The operating system and architecture Klew ran on, `"windows x86_64"`.
    /// Stamped by the caller for the same reason as `duration_ms`.
    #[serde(default)]
    pub platform: String,
    pub project: ProjectMeta,
    /// The `FileId` → path table. Paths appear here only, not on every span.
    pub files: Vec<FileEntry>,
    pub entities: Vec<Entity>,
    pub edges: Vec<Edge>,
    pub findings: Vec<Finding>,
    pub metrics: ProjectMetrics,
    /// The order to run the programs in. Present so the report can answer
    /// "what do I re-run, and in what order?" without the reader rebuilding
    /// the dependency graph by hand.
    #[serde(default)]
    pub run_order: RunOrder,
    /// What this study ships, and whether each traces cleanly to raw data.
    #[serde(default)]
    pub deliverables: Vec<crate::product::Deliverable>,
    /// Which produced datasets have independent checking, and which do not.
    #[serde(default)]
    pub qc_coverage: Vec<crate::product::QcCoverage>,
    /// Forward reachability per dataset and deliverable: what breaks if it
    /// changes. Present so a consumer need not rebuild the graph.
    #[serde(default)]
    pub impact: Vec<crate::product::Impact>,
    /// Every check in the catalogue and what it found, including the ones
    /// that found nothing. Without this "31 of 47 passed" is unverifiable.
    #[serde(default)]
    pub checks: Vec<CheckSummary>,
    /// Present only when Klew was pointed at a log directory. Empty means no
    /// logs were given, which is not the same as no errors — the report says
    /// which.
    #[serde(default)]
    pub logs: Vec<LogSummary>,
    /// Files the run left behind: logs, listings and deliverables. Names and
    /// sizes only. Empty where Klew was pointed at no such folder, which is
    /// not the same as a study that produced nothing.
    #[serde(default)]
    pub artifacts: Vec<crate::RunArtifact>,
    /// Blocks of code appearing in more than one place, with every line range.
    #[serde(default)]
    pub clones: Vec<crate::CloneGroup>,
    /// Every `PROC COMPARE` and the options it ran with.
    #[serde(default)]
    pub comparisons: Vec<crate::Comparison>,
    /// How much each QC program resembles what it checks.
    #[serde(default)]
    pub independence: Vec<crate::Independence>,
    /// Dispositions in `klew-review.json` that matched no finding in this run.
    ///
    /// Present so the report can write the review record back out without
    /// dropping them — see `ReviewEntry`.
    #[serde(default)]
    pub reviews_unmatched: Vec<crate::finding::ReviewEntry>,
    pub diagnostics: Vec<ParseDiagnostic>,
    /// Embedded deliberately: a report must be reproducible six months later,
    /// including which weights produced its scores.
    pub config: ConfigSnapshot,
}

/// Programs in dependency order, as waves.
///
/// Programs in the same wave do not depend on each other and can be run in any
/// order or in parallel. `undetermined` holds those caught in a dependency
/// cycle, which are reported rather than given an invented position — every
/// program appears exactly once across the two.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunOrder {
    /// The run as a person would describe it: named bands, cut by role first
    /// and ordered by dependency second. This is what the report shows.
    #[serde(default)]
    pub bands: Vec<RunBand>,
    /// The raw dependency levels the bands are built from. Kept because it is
    /// the answer to a different question — what could run in parallel — and
    /// because a band ordering that disagreed with it would be a bug worth
    /// being able to see.
    pub waves: Vec<Vec<crate::ids::EntityId>>,
    /// Programs caught in a dependency cycle, which are given no position
    /// rather than an invented one.
    pub undetermined: Vec<crate::ids::EntityId>,
}

/// One named band in the run order, as a person would describe it.
///
/// Waves alone answered "what has no dependency on what", which is a question
/// about the graph. The question a study lead asks is "what happens, in what
/// order" — and to that, a first wave holding the setup file, eleven macro
/// libraries, the driver and six analysis programs is not an answer. Those
/// four things happen at completely different points in a run and share a wave
/// only because none of them reads a dataset another writes.
///
/// So the bands are cut by role first and ordered by dependency second. Setup
/// and shared code come first because everything includes them; the driver
/// comes last because it is what runs the rest; the production programs in
/// between keep their dependency order, which is where a wave number is
/// genuinely the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunBand {
    /// What this band is, in words: "Build the analysis datasets", "Run the
    /// independent checks". Never "wave 2".
    pub title: String,
    /// The role every program in the band shares, where they share one.
    pub role: Option<crate::entity::ProgramRole>,
    /// Position among the numbered production steps, 1-based. `None` for the
    /// bands that are not steps — setup, shared code, the driver, and the
    /// programs nothing runs.
    pub step: Option<u32>,
    pub programs: Vec<crate::ids::EntityId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    pub id: FileId,
    /// Relative to `ProjectMeta::root`, forward-slash separated so reports are
    /// identical across platforms.
    pub path: String,
    /// Content hash of the file as read. Empty when hashing was skipped.
    ///
    /// Without this a report cannot say which version of the code it describes,
    /// and the first question an inspector asks about an audit document is
    /// exactly that. See `ProjectMeta::code_identity`.
    #[serde(default)]
    pub content_hash: String,
    /// The file's own text, so the report can show a line without the reader
    /// opening the study.
    ///
    /// Carried only for files a finding points at, and dropped entirely under
    /// `--no-snippets`. Every location in the report is a path and a line
    /// number, and a line number nobody can look at is a reference to evidence
    /// rather than the evidence; carrying the whole file is also what lets an
    /// occurrence show its *own* lines instead of the first occurrence's.
    ///
    /// `None` and empty are different: `None` means the source was not
    /// carried, an empty string means the file is empty.
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub root: String,
    pub name: String,
    pub file_count: u32,
    /// Unix timestamp.
    pub scanned_at: i64,
    /// One value standing for the exact set of file contents this report
    /// describes, derived from every file's path and `content_hash`.
    ///
    /// Two reports with the same value examined identical code; different
    /// values mean the code moved. It detects change, including deliberate
    /// change. It is **not** a tamper-proof seal — see `hash_algorithm`.
    #[serde(default)]
    pub code_identity: String,
    /// Names the hash so a reader can judge what the identity is worth, and so
    /// a later change of algorithm is visible rather than silent.
    #[serde(default)]
    pub hash_algorithm: String,
}

// `Comparison` and `FixedFinding` lived here: "what changed since a previous
// run". Nothing ever produced them. Klew has no memory of previous runs by
// design -- one run, one report (D041) -- and they went with the rest of that
// machinery. The name is now used by the PROC COMPARE record in product.rs,
// which is a different thing entirely.

/// The configuration actually used for this run.
///
/// `DATA-MODEL.md` names this type but does not specify its fields; the keyed
/// maps keep it stable as rules and weights are added, so a new metric weight
/// is not a schema change. Revisit when `klew.toml` loading lands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigSnapshot {
    /// Risk-score component weights by component name.
    pub risk_weights: BTreeMap<String, f32>,
    /// Effective thresholds, keyed `RULE.key` (`"DUP001.min_tokens"`) or
    /// `risk.key`. Flat because a new threshold must not be a schema change.
    pub thresholds: BTreeMap<String, f32>,
    /// Rule IDs disabled for this run.
    pub disabled_rules: Vec<String>,
    /// Rule IDs whose severity the user overrode, and to what.
    pub severity_overrides: BTreeMap<String, Severity>,
    /// Entity names each rule was told to ignore, by rule ID.
    pub rule_ignores: BTreeMap<String, Vec<String>>,
    /// True when `--no-snippets` was in effect.
    pub no_snippets: bool,
    /// How the study was read: every folder, or only the declared ones.
    ///
    /// In the report because it decides what was looked at, and a reader who
    /// does not know which mode produced a figure cannot use the figure.
    #[serde(default)]
    pub scan: String,
}

/// One check in the catalogue, and what it found here.
///
/// Present so "31 of 47 checks passed" is a figure a reader can take apart:
/// which 47 ran, which 16 fired, and which were switched off. A percentage
/// with no visible denominator is exactly the kind of number a lead is right
/// to distrust.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CheckSummary {
    pub rule: crate::ids::RuleId,
    /// What the check is called on screen. A check has to have a name before
    /// it can have a status: a row reading `DEAD001 · ran · 11` tells a study
    /// lead nothing they can act on.
    pub name: String,
    /// One line saying what it looks for, in the same register as the name.
    pub looks_for: String,
    /// The family it is grouped under in the report: `GPP`, `SAFE`, `DUP`…
    pub family: String,
    pub category: crate::finding::FindingCategory,
    pub severity: crate::finding::Severity,
    /// Occurrences found. Zero means the check ran and found nothing.
    pub instances: u32,
    /// False when the check did not run, so it counts as neither pass nor
    /// fail. A disabled check must never be reported as passed.
    pub ran: bool,
    /// Why it did not run, when the reason is not that somebody switched
    /// it off.
    ///
    /// A rule can need something the study does not have — RISK006 needs a
    /// driver to read an order from. It used to return no findings in that
    /// case, which the report printed as a pass: the most severe check in
    /// the tool telling a reader the run order was fine when it had never
    /// looked at one.
    #[serde(default)]
    pub skipped_because: Option<String>,
    /// Entries in this rule's `ignore_entities` that matched nothing.
    ///
    /// A typo in a suppression list leaves a study believing a rule is
    /// switched off while it keeps firing. The list is echoed back in every
    /// report, which makes it look confirmed — so the entries that did not
    /// bite have to be named.
    #[serde(default)]
    pub unmatched_ignores: Vec<String>,
}

/// How severe a log line is, in Klew's reading rather than SAS's.
///
/// Four `NOTE:` patterns are promoted to `Error` here — an uninitialized
/// variable, an implicit type conversion, a many-to-many merge, a step that
/// stopped. SAS calls them notes; each one is how a program produces a wrong
/// answer while the run finishes green, which is worse than an error.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum LogLevel {
    Note,
    Warning,
    Error,
}

/// One reportable line.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LogEntry {
    pub level: LogLevel,
    /// 1-based, in the log file.
    pub line: u32,
    /// What it means, in Klew's words.
    pub what: String,
    /// The line itself, truncated.
    pub text: String,
}

/// One log file, and what reading it found.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LogSummary {
    pub path: String,
    /// The program this log belongs to, matched by file stem. `None` where no
    /// program matched — reported rather than dropped, because a log with no
    /// program is evidence about the study too.
    pub program: Option<String>,
    pub errors: u32,
    pub warnings: u32,
    pub notes: u32,
    pub entries: Vec<LogEntry>,
    /// True where the file existed and could not be read. Distinct from a
    /// clean log, which is the whole point of recording it.
    #[serde(default)]
    pub unreadable: bool,
    /// Unix seconds, where the filesystem said.
    #[serde(default)]
    pub modified: Option<i64>,
}
