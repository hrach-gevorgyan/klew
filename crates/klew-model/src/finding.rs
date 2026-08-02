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
}
