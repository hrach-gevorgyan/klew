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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub id: FindingId,
    pub rule: RuleId,
    pub severity: Severity,
    pub category: FindingCategory,
    /// Short, template-generated.
    pub title: String,
    /// Longer, template-generated from `evidence` — never free prose.
    pub detail: String,
    pub locations: Vec<SourceSpan>,
    pub entities: Vec<EntityId>,
    pub evidence: Evidence,
    pub estimated_cost_hours: Option<f32>,
    /// Omitted under `--no-snippets`; the spans remain.
    pub snippet: Option<String>,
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
    /// DEAD003
    UnusedMacroVariable {
        name: String,
    },
    /// HARD001
    HardcodedPath {
        path: String,
    },
    /// HARD002
    HardcodedThreshold {
        literal: String,
        context: String,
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
    /// EFF002
    RepeatedRead {
        dataset: EntityId,
        reads: u32,
    },
    /// EFF003
    UnsubsettedRead {
        dataset: EntityId,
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
}
