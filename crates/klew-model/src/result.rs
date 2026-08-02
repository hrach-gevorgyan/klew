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
pub const SCHEMA_VERSION: &str = "0.1.0";

/// The root of `audit.json` — a versioned public contract (`CONSTRAINTS.md` C9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditResult {
    pub schema_version: String,
    pub klew_version: String,
    /// Unix timestamp.
    pub generated_at: i64,
    pub project: ProjectMeta,
    /// The `FileId` → path table. Paths appear here only, not on every span.
    pub files: Vec<FileEntry>,
    pub entities: Vec<Entity>,
    pub edges: Vec<Edge>,
    pub findings: Vec<Finding>,
    pub metrics: ProjectMetrics,
    pub diagnostics: Vec<ParseDiagnostic>,
    /// Embedded deliberately: a report must be reproducible six months later,
    /// including which weights produced its scores.
    pub config: ConfigSnapshot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    pub id: FileId,
    /// Relative to `ProjectMeta::root`, forward-slash separated so reports are
    /// identical across platforms.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub root: String,
    pub name: String,
    pub file_count: u32,
    /// Unix timestamp.
    pub scanned_at: i64,
}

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
    /// `cost.key`. Flat because a new threshold must not be a schema change.
    pub thresholds: BTreeMap<String, f32>,
    /// Rule IDs disabled for this run.
    pub disabled_rules: Vec<String>,
    /// Rule IDs whose severity the user overrode, and to what.
    pub severity_overrides: BTreeMap<String, Severity>,
    /// Entity names each rule was told to ignore, by rule ID.
    pub rule_ignores: BTreeMap<String, Vec<String>>,
    /// True when `--no-snippets` was in effect.
    pub no_snippets: bool,
}
