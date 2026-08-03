use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::finding::{FindingCategory, Severity};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityMetrics {
    pub loc: u32,
    /// Excluding comments and blank lines.
    pub effective_loc: u32,
    pub comment_lines: u32,
    pub comment_ratio: f32,
    pub cyclomatic_complexity: u32,
    pub max_nesting_depth: u32,
    pub macro_param_count: Option<u32>,
    pub hardcoded_literals: u32,
    pub fan_in: u32,
    pub fan_out: u32,
    pub unresolvable_ref_count: u32,
    /// Unix timestamp. `None` where no mtime or git history is available.
    pub last_modified: Option<i64>,
    pub risk: RiskScore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiskScore {
    /// 0.0 – 100.0.
    pub total: f32,
    /// Never empty and never omitted from output — a score without its
    /// breakdown violates `DECISIONS.md` D009.
    pub components: Vec<RiskComponent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiskComponent {
    /// "complexity", "fan_in", "documentation", ...
    pub name: String,
    pub raw_value: f32,
    pub normalized: f32,
    pub weight: f32,
    pub contribution: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMetrics {
    pub total_loc: u32,
    pub program_count: u32,
    pub macro_count: u32,
    pub dataset_count: u32,
    /// Every finding, whatever its kind or status. Kept whole so a consumer
    /// can still see the full picture — but it is **not** the number the
    /// report leads with, and on its own it will not reconcile with one.
    /// Use `open_problem_count` for that.
    pub findings_by_severity: BTreeMap<Severity, u32>,
    pub findings_by_category: BTreeMap<FindingCategory, u32>,
    /// Findings that are problems and not accepted — the "things to fix"
    /// headline. Present because `audit.json` is a public contract, and a
    /// machine reading it was getting 59 where the report said 41.
    #[serde(default)]
    pub open_problem_count: u32,
    /// Reviewed and accepted in `klew-baseline.toml`.
    #[serde(default)]
    pub accepted_count: u32,
    /// Things Klew could not follow. Not defects.
    #[serde(default)]
    pub limitation_count: u32,
    pub duplication_ratio: f32,
    /// Share of references that are `Literal` or `ResolvedMacroVar` — the
    /// headline honesty metric.
    pub resolution_coverage: f32,
    /// Permanent datasets only — `WORK` counted separately.
    ///
    /// `dataset_count` covers both and is the figure nobody recognises. A lead
    /// knows roughly how many datasets their study has, and they mean these.
    #[serde(default)]
    pub permanent_dataset_count: u32,
    #[serde(default)]
    pub work_dataset_count: u32,
    /// `DATA` and each `PROC`, counted across the project.
    ///
    /// How a lead sizes up an unfamiliar codebase in ten seconds: thirty-one
    /// PROC SQL steps in a study is a different codebase from one with none.
    #[serde(default)]
    pub step_census: BTreeMap<String, u32>,
}
