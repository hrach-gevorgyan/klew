use serde::{Deserialize, Serialize};

use crate::{
    ids::{EntityId, FindingId, RuleId},
    resolution::UnresolvableReason,
    span::SourceSpan,
};

/// Ordered least to most severe; `Ord` is the sort order used in reports and
/// as the key order of `findings_by_severity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FindingCategory {
    Maintainability,
    Risk,
    Efficiency,
    Traceability,
    Documentation,
}

/// Whether this is something wrong with the code, or something Klew could not
/// determine about it.
///
/// The distinction is the difference between a report a programmer can act on
/// and a list they have to triage. "This macro is never called" is a problem.
/// "This dataset name is built at run time so I could not follow it" is not a
/// defect in their code — it is a limit of static analysis, and presenting the
/// two the same way makes the whole report read as noise.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[non_exhaustive]
pub enum FindingKind {
    /// Something to fix, or at least to decide about.
    #[default]
    Problem,
    /// Something Klew could not follow. Shown separately, without a severity
    /// badge, because it says more about the analysis than about the code.
    Limitation,
}

/// Where a finding stands relative to the previous run and to the study's
/// review decisions.
///
/// A tool with no memory gets run once. A lead who fixed six things last week
/// and cannot see that they are gone has no reason to open the report again,
/// and a finding the team has already reviewed and accepted must not come back
/// wearing the same badge as a genuinely new one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[non_exhaustive]
pub enum FindingStatus {
    /// Appeared since the run this was compared against. With no comparison
    /// run, everything is `New` — which is honest: nothing is known to be old.
    #[default]
    New,
    /// Present in the previous run too, and not accepted.
    Persisting,
    /// Reviewed and accepted in `klew-baseline.toml`. Still reported, never
    /// hidden: a tool that silently drops findings cannot be audit evidence.
    Accepted,
}

/// A recorded decision that a finding is understood and not going to be acted
/// on. The rationale is the point — in a regulated setting "reviewed, accepted,
/// because X, by Y, on Z" is the artifact an inspector asks for, and it is
/// worth more than the finding it dismisses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acceptance {
    pub reason: String,
    pub who: String,
    /// As written in the baseline file. Free text so an organisation's own
    /// date convention survives; Klew does not parse or validate it.
    pub date: String,
}

/// One occurrence inside an aggregated finding.
///
/// Ten hardcoded paths in one setup file is one thing to fix, not ten. The
/// occurrences still have to be listed — a reader has to be able to go to each
/// line — but as rows inside a card rather than as ten cards that differ only
/// in a path nobody reads twice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FindingInstance {
    pub at: SourceSpan,
    /// What distinguishes this occurrence: the path, the macro name, the
    /// dataset. Empty where the line number is the whole story.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub id: FindingId,
    pub rule: RuleId,
    #[serde(default)]
    pub kind: FindingKind,
    #[serde(default)]
    pub status: FindingStatus,
    /// Set when `klew-baseline.toml` matched this finding.
    #[serde(default)]
    pub acceptance: Option<Acceptance>,
    /// Stable across runs and insensitive to line-number drift, so a finding
    /// can be recognised as the same one after the file around it is edited.
    /// See `Finding::key`.
    #[serde(default)]
    pub key: String,
    pub severity: Severity,
    pub category: FindingCategory,
    /// Short, template-generated. Written for the person who owns the code,
    /// not for whoever wrote the rule.
    pub title: String,
    /// What was found and why it matters here. Template-generated from
    /// `evidence` — never free prose.
    pub detail: String,
    /// What to do about it. `None` only where there is genuinely nothing to
    /// do, which for a `Problem` means the rule needs rethinking.
    #[serde(default)]
    pub remedy: Option<String>,
    pub locations: Vec<SourceSpan>,
    /// The occurrences this finding aggregates. Empty when the finding is a
    /// single occurrence and `locations` says everything.
    #[serde(default)]
    pub instances: Vec<FindingInstance>,
    /// One conclusion drawn across the occurrences, where the rule has one.
    /// "16 macros nothing calls" is a count; "m_legacy.sas is entirely unused
    /// — 5 of 5" is what a reader can act on.
    #[serde(default)]
    pub summary: Option<String>,
    pub entities: Vec<EntityId>,
    pub evidence: Evidence,
    /// Omitted under `--no-snippets`; the spans remain.
    pub snippet: Option<String>,
}

impl Finding {
    /// Identity across runs: rule, file, and title.
    ///
    /// Deliberately excludes the line number. Adding a comment at the top of a
    /// program shifts every line below it, and a key built on line numbers
    /// would report the whole file as newly broken and the old findings as
    /// fixed — the exact opposite of the truth, on the most ordinary edit
    /// there is. The title carries the entity names, which is what actually
    /// distinguishes two findings of the same rule in the same file.
    ///
    /// The residual cost: two findings of one rule in one file with identical
    /// titles collapse to one key. `HARD001` on two identical paths in the
    /// same file is the realistic case, and treating those as one reviewable
    /// decision is defensible.
    pub fn key(rule: &str, file_path: &str, title: &str) -> String {
        format!("{rule}|{file_path}|{title}")
    }
}

/// Structured, machine-readable basis for a finding — one variant per rule.
/// Keeps `detail` reproducible and lets downstream consumers reason about
/// findings without parsing English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
#[non_exhaustive]
pub enum Evidence {
    DeadMacro {
        name: String,
        defined_at: SourceSpan,
    },
    Duplication {
        clone_group: u32,
        token_count: u32,
        occurrences: u32,
    },
    SinglePointOfFailure {
        dependents: Vec<EntityId>,
        fan_in: u32,
    },
    UnresolvableReference {
        raw_text: String,
        reason: UnresolvableReason,
    },
    CircularDependency {
        cycle: Vec<EntityId>,
    },
    ComplexityHotspot {
        complexity: u32,
        comment_ratio: f32,
    },
    RedundantSort {
        dataset: EntityId,
        first: SourceSpan,
        second: SourceSpan,
    },
    /// TRACE002 — an `%include` resolving outside the scanned root.
    ExternalInclude {
        target: String,
    },
    /// FMT001 — one format name, several `PROC FORMAT` definitions. Every
    /// definition is carried, because the finding is the disagreement between
    /// them rather than any one of them.
    DuplicateFormat {
        name: String,
        definitions: Vec<SourceSpan>,
    },
    /// SAFE001 — a step whose input and output are the same dataset.
    SourceOverwritten {
        dataset: String,
    },
    /// SAFE002 — one permanent dataset, several programs writing it.
    MultipleWriters {
        dataset: String,
        writers: Vec<EntityId>,
    },
    /// SAFE010 / SAFE011 — a MERGE that will join the wrong records.
    UnsafeMerge {
        datasets: Vec<String>,
        reason: String,
    },
    /// GPP020 — one global option given more than one value across the study.
    ConflictingOption {
        option: String,
        values: Vec<String>,
    },
    /// QC020 — a `PROC COMPARE` whose options let differences through, with
    /// one entry per reason it does.
    WeakComparison {
        base: String,
        reasons: Vec<String>,
    },
    /// QC021 — comparisons whose result nothing reads.
    UncheckedComparison {
        program: String,
        comparisons: u32,
    },
    /// GPP021 — a logging option that removes evidence.
    SuppressedLogging {
        option: String,
    },
    /// SAFE020 — a step whose input the code does not name.
    ImplicitReference {
        detail: String,
    },
    /// SAFE021 — read earlier in the file than it is written.
    ReadBeforeWrite {
        dataset: String,
        read_at: SourceSpan,
        written_at: SourceSpan,
    },
    /// LOG001-003 — what a real run recorded.
    LogFindings {
        log: String,
        level: String,
        count: u32,
    },
    /// QC010 — how much of a QC program is the same code as the program it
    /// checks. `ratio` is 0.0–1.0.
    QcSimilarity {
        qc_program: String,
        dev_program: String,
        ratio: f32,
    },
    /// FMT002 — a format applied but defined outside the scanned code.
    UndefinedFormat {
        name: String,
    },
    /// TRACE003 — `%name(...)` with no definition anywhere in the project.
    UndefinedMacro {
        name: String,
    },
    /// TRACE004 — consumed but never produced here: the project's true input
    /// boundary, which is usually legitimate and always worth stating.
    ExternalInput {
        dataset: EntityId,
    },
    /// DEAD002 — written and never read. May be a deliverable.
    OrphanedOutput {
        dataset: EntityId,
    },
    /// HARD001
    HardcodedPath {
        path: String,
    },
    /// MAINT001
    ExcessiveParameters {
        count: u32,
        threshold: u32,
    },
    /// MAINT002
    DeepNesting {
        depth: u32,
        threshold: u32,
    },
    /// TRACE005
    GeneratedCode {
        program: String,
        how: String,
        occurrences: u32,
    },
    /// RUN001, RUN002. `what` is "log" or "listing" — spelled out rather
    /// than named `kind`, which serde reserves for the enum tag.
    MissingArtifact {
        program: String,
        what: String,
    },
    /// RUN003
    OrphanedArtifact {
        path: String,
        what: String,
    },
    /// RUN004
    EmptyArtifact {
        path: String,
        what: String,
    },
    /// RUN005
    EmptyProgram {
        program: String,
    },
    /// DOC001
    MissingHeader {
        searched_lines: u32,
    },
    /// DOC002
    UndocumentedMacro {
        name: String,
    },
    /// DOC003
    LowCommentRatio {
        ratio: f32,
        threshold: f32,
        loc: u32,
    },
    /// RISK004 — complex, undocumented and untouched. Per D010 this describes
    /// the program and never the person who wrote it.
    StaleComplexProgram {
        complexity: u32,
        comment_ratio: f32,
        days_since_modified: u32,
    },
    /// RISK005 — Klew's own coverage: what it could not read.
    UnparseableProgram {
        diagnostics: u32,
        first_message: String,
    },
    /// RISK006 — a driver runs a program before the program that creates its
    /// input. Positions are 1-based steps in the driver's `%include` order,
    /// because that is how a reader counts them when they open the file.
    DriverOrderViolation {
        driver: EntityId,
        reader: EntityId,
        reader_position: u32,
        writer: EntityId,
        writer_position: u32,
        dataset: EntityId,
    },
    /// DEAD004 — a program no driver runs.
    UnreachableProgram {
        drivers: Vec<EntityId>,
    },
}
