//! `klew.toml` loading, with documented defaults.
//!
//! A missing config file is not an error (`CONSTRAINTS.md` C8) — a malformed or
//! misspelled one is. A weight the user meant to set but typo'd would silently
//! change every risk score, which is the same failure mode as a silently
//! dropped dataset reference.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use klew_model::{ConfigSnapshot, Severity};
use serde::Deserialize;

pub const CONFIG_FILE_NAME: &str = "klew.toml";

/// Risk-score components, in the order they appear in output. The defaults are
/// Klew's published starting point, not a validated model — D009 exists so an
/// organization can argue with them and change them.
const DEFAULT_RISK_WEIGHTS: &[(&str, f32)] = &[
    ("complexity", 0.25),
    ("documentation", 0.15),
    ("duplication", 0.10),
    ("fan_in", 0.20),
    ("staleness", 0.10),
    ("unresolvable_refs", 0.20),
];

/// Defaults from `RULES-CATALOG.md`. `DOC003.*` are not given there and are
/// Klew's own starting point.
const DEFAULT_THRESHOLDS: &[(&str, f32)] = &[
    ("DOC001.header_lines", 20.0),
    ("DOC003.comment_ratio_threshold", 0.05),
    ("DOC003.min_loc", 50.0),
    ("DUP001.min_tokens", 50.0),
    ("MAINT001.max_params", 10.0),
    ("MAINT002.max_nesting_depth", 5.0),
    ("RISK001.fan_in_threshold", 10.0),
    ("RISK002.comment_ratio_threshold", 0.05),
    ("RISK002.complexity_threshold", 20.0),
    // Risk-score scaling. Not tied to a rule: these are where a component
    // reaches full risk in the composite score.
    ("risk.staleness_days", 365.0),
    ("risk.unresolvable_refs", 5.0),
    ("cost.hourly_rate", 75.0),
    ("cost.maintenance_factor", 0.05),
];

/// HARD002 has high false-positive risk and ships disabled per
/// `RULES-CATALOG.md`.
const DEFAULT_DISABLED_RULES: &[&str] = &["HARD002"];

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{path}: could not be read: {source}")]
    Unreadable {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{path}: {source}")]
    Malformed {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error(
        "{path}: [risk.weights] has no component named `{name}`; known components are {known}"
    )]
    UnknownRiskWeight {
        path: PathBuf,
        name: String,
        known: String,
    },

    #[error("{path}: [risk.weights] {name} = {value}: weights must be zero or greater")]
    NegativeRiskWeight {
        path: PathBuf,
        name: String,
        value: f32,
    },

    #[error(
        "{path}: [rules.{rule}] severity_override = \"{value}\": expected one of \
         info, low, medium, high, critical"
    )]
    UnknownSeverity {
        path: PathBuf,
        rule: String,
        value: String,
    },
}

/// The effective configuration for a run: defaults with the user's `klew.toml`
/// applied over them. Every value is present, so downstream code never asks
/// "was this configured?".
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub risk_weights: BTreeMap<String, f32>,
    /// Keyed `RULE.key` or `cost.key`.
    pub thresholds: BTreeMap<String, f32>,
    pub disabled_rules: Vec<String>,
    pub severity_overrides: BTreeMap<String, Severity>,
    pub rule_ignores: BTreeMap<String, Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            risk_weights: DEFAULT_RISK_WEIGHTS
                .iter()
                .map(|(name, weight)| ((*name).to_string(), *weight))
                .collect(),
            thresholds: DEFAULT_THRESHOLDS
                .iter()
                .map(|(name, value)| ((*name).to_string(), *value))
                .collect(),
            disabled_rules: DEFAULT_DISABLED_RULES
                .iter()
                .map(|rule| (*rule).to_string())
                .collect(),
            severity_overrides: BTreeMap::new(),
            rule_ignores: BTreeMap::new(),
        }
    }
}

impl Config {
    /// Loads `<project>/klew.toml`, or the documented defaults if it is absent.
    pub fn load_from_project(project_root: &Path) -> Result<Config, ConfigError> {
        Config::load(&project_root.join(CONFIG_FILE_NAME))
    }

    /// Loads a specific config file, or the documented defaults if it is absent.
    pub fn load(path: &Path) -> Result<Config, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Config::default())
            }
            Err(source) => {
                return Err(ConfigError::Unreadable {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };

        let raw: RawConfig = toml::from_str(&text).map_err(|source| ConfigError::Malformed {
            path: path.to_path_buf(),
            source,
        })?;

        raw.into_config(path)
    }

    /// The record of what this run actually used, for embedding in the report.
    pub fn to_snapshot(&self, no_snippets: bool) -> ConfigSnapshot {
        ConfigSnapshot {
            risk_weights: self.risk_weights.clone(),
            thresholds: self.thresholds.clone(),
            disabled_rules: self.disabled_rules.clone(),
            severity_overrides: self.severity_overrides.clone(),
            rule_ignores: self.rule_ignores.clone(),
            no_snippets,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default)]
    risk: RawRisk,
    #[serde(default)]
    rules: RawRules,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRisk {
    #[serde(default)]
    weights: BTreeMap<String, f32>,
}

#[derive(Debug, Default, Deserialize)]
struct RawRules {
    /// An explicit list replaces the default rather than adding to it — the
    /// user's list is their full intent, including re-enabling HARD002.
    #[serde(default)]
    disabled: Option<Vec<String>>,
    /// Remaining keys are `[rules.<RULEID>]` tables. Rule IDs are not validated
    /// against a registry: it does not exist until Phase 6.
    #[serde(flatten)]
    per_rule: BTreeMap<String, RawRule>,
}

#[derive(Debug, Default, Deserialize)]
struct RawRule {
    #[serde(default)]
    severity_override: Option<String>,
    #[serde(default)]
    ignore_entities: Option<Vec<String>>,
    /// Every other key in the table is a numeric threshold.
    #[serde(flatten)]
    thresholds: BTreeMap<String, f32>,
}

impl RawConfig {
    fn into_config(self, path: &Path) -> Result<Config, ConfigError> {
        let mut config = Config::default();

        for (name, weight) in self.risk.weights {
            if !config.risk_weights.contains_key(&name) {
                return Err(ConfigError::UnknownRiskWeight {
                    path: path.to_path_buf(),
                    name,
                    known: DEFAULT_RISK_WEIGHTS
                        .iter()
                        .map(|(known, _)| *known)
                        .collect::<Vec<_>>()
                        .join(", "),
                });
            }
            if weight < 0.0 {
                return Err(ConfigError::NegativeRiskWeight {
                    path: path.to_path_buf(),
                    name,
                    value: weight,
                });
            }
            config.risk_weights.insert(name, weight);
        }

        if let Some(disabled) = self.rules.disabled {
            config.disabled_rules = disabled;
        }

        for (rule, table) in self.rules.per_rule {
            for (key, value) in table.thresholds {
                config.thresholds.insert(format!("{rule}.{key}"), value);
            }

            if let Some(name) = table.severity_override {
                let severity =
                    parse_severity(&name).ok_or_else(|| ConfigError::UnknownSeverity {
                        path: path.to_path_buf(),
                        rule: rule.clone(),
                        value: name,
                    })?;
                config.severity_overrides.insert(rule.clone(), severity);
            }

            if let Some(entities) = table.ignore_entities {
                config.rule_ignores.insert(rule, entities);
            }
        }

        Ok(config)
    }
}

/// Config spells severities in lower case; the JSON contract capitalizes them,
/// so this cannot just defer to the model's `Deserialize`.
fn parse_severity(name: &str) -> Option<Severity> {
    match name.to_ascii_lowercase().as_str() {
        "info" => Some(Severity::Info),
        "low" => Some(Severity::Low),
        "medium" => Some(Severity::Medium),
        "high" => Some(Severity::High),
        "critical" => Some(Severity::Critical),
        _ => None,
    }
}

impl Config {
    /// The metrics configuration this run implies.
    ///
    /// Weights and thresholds come from `klew.toml` rather than from constants
    /// in `klew-metrics`, which is what makes a score arguable: D009 exists so
    /// an organization can disagree with the defaults and change them.
    pub fn metrics_config(&self, now: i64) -> klew_metrics::MetricsConfig {
        let threshold =
            |key: &str, fallback: f32| self.thresholds.get(key).copied().unwrap_or(fallback);

        klew_metrics::MetricsConfig {
            weights: self.risk_weights.clone(),
            thresholds: klew_metrics::RiskThresholds {
                complexity: threshold("RISK002.complexity_threshold", 20.0),
                fan_in: threshold("RISK001.fan_in_threshold", 10.0),
                comment_ratio: threshold("DOC003.comment_ratio_threshold", 0.05),
                unresolvable_refs: threshold("risk.unresolvable_refs", 5.0),
                staleness_days: threshold("risk.staleness_days", 365.0),
            },
            duplication_min_tokens: threshold("DUP001.min_tokens", 50.0).max(0.0) as usize,
            now,
        }
    }
}
