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
    // Documented in the catalogue since QC010 was written and registered
    // nowhere, so the report's own list of numbers did not contain the
    // three that decide whether a QC program counts as a copy.
    ("QC010.shingle_tokens", 5.0),
    ("QC010.notable_ratio", 0.25),
    ("QC010.review_ratio", 0.50),
    ("MAINT001.max_params", 10.0),
    ("MAINT002.max_nesting_depth", 5.0),
    ("RISK001.fan_in_threshold", 10.0),
    ("RISK002.comment_ratio_threshold", 0.05),
    ("RISK002.complexity_threshold", 20.0),
    // Risk-score scaling. Not tied to a rule: these are where a component
    // reaches full risk in the composite score.
    ("risk.staleness_days", 365.0),
    ("risk.unresolvable_refs", 5.0),
];

/// Nothing ships disabled. A rule that has to be switched off by default is a
/// rule that was not worth writing — HARD002 shipped that way and was removed
/// rather than left as permanent dead weight (D036).
const DEFAULT_DISABLED_RULES: &[&str] = &[];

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
        "[roles.overrides] \"{path}\" = \"{value}\": expected one of setup, \
         macrolibrary, driver, production, qc, output, adhoc, unclassified"
    )]
    UnknownRole { path: String, value: String },

    #[error(
        "{path}: [logs] ignore has no pattern named \"{value}\"; name it either as \n         the text appears in the log or as the phrase appears in the report"
    )]
    UnknownLogPattern { path: PathBuf, value: String },

    #[error(
        "{path}: [layout] mode = \"{value}\": expected \"everything\" (read every \
         .sas under the study) or \"declared\" (read only the folders named here)"
    )]
    UnknownScanMode { path: PathBuf, value: String },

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
    /// Keyed `RULE.key` or `risk.key`.
    pub thresholds: BTreeMap<String, f32>,
    pub disabled_rules: Vec<String>,
    pub severity_overrides: BTreeMap<String, Severity>,
    pub rule_ignores: BTreeMap<String, Vec<String>>,
    /// The study's own output macros. Empty by default: Klew reports no
    /// deliverable it has not been shown how to recognise.
    pub output_macros: Vec<klew_sas::OutputMacro>,
    /// How this study marks QC, and any roles set by hand.
    pub roles: klew_graph::RoleConfig,
    /// Which libraries QC coverage is reported for. ADaM by default; some
    /// shops double-programme SDTM too and can say so.
    pub qc_scope: klew_graph::QcScope,
    /// The study's folder structure. Empty unless `[layout]` was written;
    /// detection fills it in later, at the point the file list is known.
    pub layout: klew_model::Layout,
    /// How much of the folder to read. See ScanMode.
    pub scan: ScanMode,
    /// Log patterns this study has switched off, as written in the config.
    pub log_ignores: Vec<String>,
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
            output_macros: Vec::new(),
            roles: klew_graph::RoleConfig::default(),
            qc_scope: Default::default(),
            layout: klew_model::Layout::default(),
            scan: ScanMode::default(),
            log_ignores: Vec::new(),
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
            scan: self.scan.word().to_string(),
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
    #[serde(default)]
    outputs: RawOutputs,
    #[serde(default)]
    roles: RawRoles,
    #[serde(default)]
    layout: RawLayout,
    #[serde(default)]
    logs: RawLogs,
}

/// Log patterns this study does not want reported.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLogs {
    /// Named either as the text appears in the log or as the phrase appears in
    /// the report. An entry matching neither is an error, not a no-op.
    #[serde(default)]
    ignore: Vec<String>,
}

/// How much of the folder Klew reads.
///
/// Two answers, because there are two honest ones and no way to guess between
/// them. Every study is laid out differently, so detection is a suggestion and
/// never a fact.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ScanMode {
    /// Read every `.sas` under the root, wherever it is.
    ///
    /// Nothing is missed, and the cost is noise: a folder of vendor code, an
    /// archive of last year's programs and a colleague's scratch directory are
    /// all read as part of the study, and everything the study does not build
    /// is reported as unexplained. The run says how much it took in, so the
    /// noise is at least accounted for.
    #[default]
    Everything,
    /// Read only what `[layout]` declares, and say what was left out.
    ///
    /// For a study whose structure is written down. Programs outside the
    /// declared folders are not analysed and not silently dropped either — the
    /// count is reported, because "we did not look there" is a fact about the
    /// audit that belongs in it.
    Declared,
}

impl ScanMode {
    pub fn word(self) -> &'static str {
        match self {
            ScanMode::Everything => "everything",
            ScanMode::Declared => "declared",
        }
    }
}

/// Where the study keeps its things.
///
/// Every field is a list of directories, project-relative. Writing any of them
/// replaces detection outright for that run: a team that has written the
/// structure down has said what it is, and merging a guess into it would
/// produce a layout nobody wrote.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLayout {
    /// "everything" or "declared". Absent means everything.
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    setup: Vec<String>,
    #[serde(default)]
    macros: Vec<String>,
    #[serde(default)]
    programs: Vec<String>,
    #[serde(default)]
    qc: Vec<String>,
    #[serde(default)]
    output: Vec<String>,
    #[serde(default)]
    logs: Vec<String>,
}

impl RawLayout {
    fn into_layout(self) -> klew_model::Layout {
        use klew_model::Area;
        let pairs = [
            (Area::Setup, self.setup),
            (Area::Macros, self.macros),
            (Area::Programs, self.programs),
            (Area::Qc, self.qc),
            (Area::Output, self.output),
            (Area::Logs, self.logs),
        ];
        klew_model::Layout::new(
            pairs
                .into_iter()
                .flat_map(|(area, dirs)| dirs.into_iter().map(move |dir| (area, dir))),
        )
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoles {
    /// Librefs a QC program writes to. Empty by default: Klew does not guess
    /// that a library called `qc` means QC, because in some studies it does
    /// not. `PROC COMPARE` needs no configuration and carries the detection
    /// on its own.
    #[serde(default)]
    qc_libraries: Vec<String>,
    /// Path fragments marking a QC program: `qc_`, `/validation/`.
    #[serde(default)]
    qc_patterns: Vec<String>,
    /// Roles set by hand, keyed by path. Beats every inference.
    #[serde(default)]
    overrides: BTreeMap<String, String>,
    /// Libraries QC coverage is reported for. Defaults to ADaM; a shop that
    /// double-programmes SDTM sets `qc_scope = ["adam", "sdtm"]`.
    #[serde(default)]
    qc_scope: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutputs {
    /// The study's own deliverable-producing macros. Klew recognises `ods
    /// <destination> file=` and `proc export outfile=` without being told,
    /// because those mean the same thing everywhere; wrapper macros differ per
    /// organisation and are never guessed at.
    #[serde(default)]
    macros: Vec<RawOutputMacro>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutputMacro {
    name: String,
    /// The keyword argument naming the file. Only a named argument is read.
    file_param: String,
    /// `rtf`, `pdf`, `excel`, `csv`, `html`, or omitted.
    #[serde(default)]
    kind: Option<String>,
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
    /// user's list is their full intent.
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

        config.roles.qc_libraries = self
            .roles
            .qc_libraries
            .iter()
            .map(|l| l.to_ascii_uppercase())
            .collect();
        config.roles.qc_patterns = self.roles.qc_patterns.clone();
        if !self.roles.qc_scope.is_empty() {
            config.qc_scope = klew_graph::QcScope {
                libraries: self
                    .roles
                    .qc_scope
                    .iter()
                    .map(|l| l.to_ascii_uppercase())
                    .collect(),
            };
        }
        for (path, role) in &self.roles.overrides {
            // An unrecognised role name is a typo worth failing on: silently
            // ignoring it would leave the program classified by inference
            // while the user believes they have set it.
            let parsed =
                klew_model::ProgramRole::parse(role).ok_or_else(|| ConfigError::UnknownRole {
                    path: path.clone(),
                    value: role.clone(),
                })?;
            config
                .roles
                .overrides
                .insert(klew_graph::normalize_path(path), parsed);
        }

        for entry in &self.logs.ignore {
            // A typo here is the worst kind of silent failure: the team
            // believes they switched a pattern off, and it keeps appearing in
            // every report with no signal that the line did nothing.
            if !crate::logs::names_a_pattern(entry) {
                return Err(ConfigError::UnknownLogPattern {
                    path: path.to_path_buf(),
                    value: entry.clone(),
                });
            }
        }
        config.log_ignores = self.logs.ignore.clone();

        // A typo is refused rather than defaulted. Silently reading "declred"
        // as "everything" would mean auditing folders the study said to leave
        // out, and reporting on a colleague's scratch directory as if it were
        // production code.
        config.scan = match self.layout.mode.as_deref() {
            None | Some("everything") => ScanMode::Everything,
            Some("declared") => ScanMode::Declared,
            Some(other) => {
                return Err(ConfigError::UnknownScanMode {
                    path: path.to_path_buf(),
                    value: other.to_string(),
                })
            }
        };
        config.layout = self.layout.into_layout();

        for entry in self.outputs.macros {
            // An unrecognised kind is a typo worth surfacing, but not worth
            // failing a run over: the deliverable is still found, and grouping
            // it as `Other` loses nothing a reader depends on.
            let kind = match entry.kind.as_deref() {
                None => klew_model::OutputKind::Other,
                Some(text) => klew_model::OutputKind::from_hint(text),
            };
            config.output_macros.push(klew_sas::OutputMacro {
                name: entry.name.to_ascii_uppercase(),
                file_param: entry.file_param,
                kind,
            });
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
