//! What a rule gets to look at.

use std::collections::{BTreeMap, HashMap};

use klew_graph::ProjectGraph;
use klew_lexer::LexResult;
use klew_metrics::CloneGroup;
use klew_model::{EntityId, EntityMetrics, FileId, Severity};
use klew_sas::ParsedFile;

/// One program, as the rules see it.
#[derive(Debug, Clone, Copy)]
pub struct ProgramView<'a> {
    pub file: FileId,
    pub path: &'a str,
    pub lexed: &'a LexResult,
    pub parsed: &'a ParsedFile,
    /// The graph entity for this file, so a rule can reach its metrics.
    pub entity: EntityId,
}

/// Thresholds a rule reads, keyed the way `klew.toml` writes them
/// (`DUP001.min_tokens`). A rule asks for what it needs and supplies its own
/// documented default, so a missing key is never a silent zero.
#[derive(Debug, Clone, Default)]
pub struct Thresholds(pub BTreeMap<String, f32>);

impl Thresholds {
    pub fn get(&self, key: &str, default: f32) -> f32 {
        self.0.get(key).copied().unwrap_or(default)
    }

    pub fn count(&self, key: &str, default: u32) -> u32 {
        self.get(key, default as f32).max(0.0) as u32
    }
}

/// Everything a rule may consult. Assembled once and shared, so no rule can
/// change what another one sees.
pub struct AnalysisContext<'a> {
    pub graph: &'a ProjectGraph,
    pub programs: Vec<ProgramView<'a>>,
    pub metrics: HashMap<EntityId, EntityMetrics>,
    pub clones: &'a [CloneGroup],
    pub thresholds: Thresholds,
    /// Rule IDs the user turned off, uppercased.
    pub disabled: Vec<String>,
    /// Severity overrides by rule ID, uppercased.
    pub severity_overrides: BTreeMap<String, Severity>,
    /// Entity names a rule was told to ignore, by rule ID.
    pub ignores: BTreeMap<String, Vec<String>>,
    /// Ignore entries that have suppressed something during this run.
    ///
    /// Interior mutability because rules take the context by shared
    /// reference, and the alternative — threading a mutable accumulator
    /// through every rule — would put bookkeeping in forty-five signatures
    /// to answer one question the registry asks once.
    pub consumed_ignores: std::cell::RefCell<std::collections::BTreeSet<(String, String)>>,
    /// Logs from a real run, where Klew was given any. Empty means none were
    /// provided — which is not the same as a clean run, and the rules that
    /// read this must not treat it as one.
    pub logs: Vec<klew_model::LogSummary>,
    /// Files the run left behind: logs, listings and deliverables, by name
    /// and size. Empty means Klew was shown no such folder, which is not the
    /// same as a study that produced nothing — a rule reading this must not
    /// treat an empty list as evidence.
    pub artifacts: Vec<klew_model::RunArtifact>,
    /// Where this study keeps its things, configured or detected. Empty means
    /// unknown, which every rule must read as an absence of evidence rather
    /// than as evidence that no such folder exists.
    pub layout: klew_model::Layout,
    /// Passed in rather than read from the clock, so a run is reproducible.
    pub now: i64,
}

impl<'a> AnalysisContext<'a> {
    pub fn program_by_file(&self, file: FileId) -> Option<&ProgramView<'a>> {
        self.programs.iter().find(|p| p.file == file)
    }

    pub fn program_by_entity(&self, entity: EntityId) -> Option<&ProgramView<'a>> {
        self.programs.iter().find(|p| p.entity == entity)
    }

    pub fn metrics_of(&self, entity: EntityId) -> Option<&EntityMetrics> {
        self.metrics.get(&entity)
    }

    pub fn entity_name(&self, entity: EntityId) -> String {
        self.graph
            .entity(entity)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "<unknown>".to_string())
    }

    /// The name to *show*, as opposed to the one used for matching.
    ///
    /// Normalisation uppercases everything so `Work.ADSL` and `work.adsl` are
    /// one node. That is right for the graph and wrong on the page: nobody
    /// writes `MACROS/MSTD_SETUP.SAS`, and a report that shouts file paths
    /// reads like a machine talking to itself.
    ///
    /// Paths and macro names come back as written. Dataset names stay
    /// normalised — `ADAM.ADSL` is how a dataset is written in a spec, an SAP
    /// and a define.xml, so uppercase there is the convention rather than a
    /// leak.
    pub fn display_name(&self, entity: EntityId) -> String {
        self.graph
            .entity(entity)
            .map(|e| match e.kind {
                klew_model::EntityKind::Dataset => e.name.clone(),
                _ => e.raw_name.clone(),
            })
            .unwrap_or_else(|| "<unknown>".to_string())
    }

    /// Path of the file an entity lives in, for detail text that a reviewer
    /// can act on.
    pub fn file_path(&self, file: FileId) -> String {
        self.program_by_file(file)
            .map(|p| p.path.to_string())
            .unwrap_or_else(|| "<unknown file>".to_string())
    }

    /// Whether this rule was told to leave a named entity alone. ADSL has
    /// legitimately enormous fan-in in every study, and an allowlist is how a
    /// site says so once rather than dismissing the finding every time.
    pub fn is_ignored(&self, rule: &str, name: &str) -> bool {
        let Some(names) = self.ignores.get(rule) else {
            return false;
        };
        let Some(hit) = names.iter().find(|n| n.eq_ignore_ascii_case(name)) else {
            return false;
        };

        // Recorded so the report can tell an entry that suppressed something
        // from one that matched nothing. Without this, a rule that filters
        // internally consumes the entry silently and the central pass, seeing
        // nothing left to drop, calls a working suppression broken.
        self.consumed_ignores
            .borrow_mut()
            .insert((rule.to_string(), hit.clone()));
        true
    }

    /// Whether this entry has already suppressed something, anywhere.
    pub fn ignore_was_used(&self, rule: &str, name: &str) -> bool {
        self.consumed_ignores
            .borrow()
            .contains(&(rule.to_string(), name.to_string()))
    }
}
