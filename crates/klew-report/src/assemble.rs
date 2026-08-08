//! Assembling `AuditResult` — the versioned contract (`CONSTRAINTS.md` C9).

use std::collections::{HashMap, HashSet};

use klew_graph::ProjectGraph;
use klew_metrics::ProjectAnalysis;
use klew_model::{
    AuditResult, ConfigSnapshot, Entity, Evidence, FileEntry, FileId, Finding, ProjectMeta,
    ProjectMetrics, SCHEMA_VERSION,
};

pub struct ReportInput<'a> {
    pub project_root: String,
    pub project_name: String,
    /// Unix seconds. Passed in rather than read from the clock so a run is
    /// reproducible and a test can pin it.
    pub generated_at: i64,
    /// Identifies the exact code this report describes. Empty when not
    /// computed; the report then says so rather than implying it is unknown.
    pub code_identity: String,
    pub hash_algorithm: String,
    /// What each program is for, so the report can show the execution order
    /// the way the study actually runs rather than as flat waves.
    pub roles: std::collections::BTreeMap<klew_model::EntityId, klew_model::ProgramRole>,
    /// Which libraries QC coverage is reported for. ADaM by default.
    pub qc_scope: klew_graph::QcScope,
    /// Dispositions that matched no finding this run, passed straight through
    /// so the report can write the review record back out whole.
    pub reviews_unmatched: Vec<klew_model::ReviewEntry>,
    /// Notes from outside the graph — currently review entries that matched
    /// nothing. Carried in the report so they reach the reader rather than
    /// scrolling past on a terminal.
    pub extra_diagnostics: Vec<klew_model::ParseDiagnostic>,
    pub files: Vec<FileEntry>,
    pub graph: &'a ProjectGraph,
    pub analysis: &'a ProjectAnalysis,
    pub findings: Vec<Finding>,
    /// Every check in the catalogue and what it found, including the ones
    /// that found nothing — the denominator of the practices health figure.
    pub checks: Vec<klew_model::CheckSummary>,
    /// Empty unless Klew was pointed at a log directory.
    pub logs: Vec<klew_model::LogSummary>,
    pub artifacts: Vec<klew_model::RunArtifact>,
    pub comparisons: Vec<klew_model::Comparison>,
    pub independence: Vec<klew_model::Independence>,
    pub config: ConfigSnapshot,
    /// Decoded source per file, for snippets.
    pub sources: HashMap<FileId, String>,
    /// False under `--no-snippets`: spans are kept, source text is not, so the
    /// report can travel under looser controls than the code it describes.
    pub include_snippets: bool,
}

/// Lines of context either side of a finding's location.
const SNIPPET_CONTEXT: u32 = 2;

pub fn build(input: ReportInput) -> AuditResult {
    let metrics_by_entity: HashMap<_, _> = input
        .analysis
        .entity_metrics
        .iter()
        .cloned()
        .collect::<HashMap<_, _>>();

    let entities: Vec<Entity> = input
        .graph
        .entities()
        .iter()
        .map(|entity| {
            let mut entity = entity.clone();
            entity.metrics = metrics_by_entity.get(&entity.id).cloned();
            entity.role = input.roles.get(&entity.id).copied();
            entity
        })
        .collect();

    let findings: Vec<Finding> = input
        .findings
        .into_iter()
        .map(|mut finding| {
            finding.snippet = input
                .include_snippets
                .then(|| snippet_for(&finding, &input.sources))
                .flatten();
            finding
        })
        .collect();

    // The findings are in the report; counting them into the metrics as well
    // gave a machine reading audit.json one number and a reader another, and
    // nothing consumed either (D042).
    let metrics: ProjectMetrics = input.analysis.project.clone();

    let mut result = AuditResult {
        // Both stamped by the caller once the run is over. Measuring them here
        // would make every whole-report comparison in the suite depend on the
        // machine and the moment.
        duration_ms: 0,
        platform: String::new(),
        checks: input.checks,
        logs: input.logs,
        artifacts: input.artifacts,
        comparisons: input.comparisons,
        independence: input.independence,
        clones: input
            .analysis
            .clones
            .iter()
            .map(|group| klew_model::CloneGroup {
                id: group.id,
                lines: group
                    .occurrences
                    .iter()
                    .map(|o| o.span.line_end.saturating_sub(o.span.line_start) + 1)
                    .max()
                    .unwrap_or(0),
                occurrences: group.occurrences.iter().map(|o| o.span).collect(),
            })
            .collect(),
        schema_version: SCHEMA_VERSION.to_string(),
        klew_version: env!("CARGO_PKG_VERSION").to_string(),
        generated_at: input.generated_at,
        project: ProjectMeta {
            root: input.project_root,
            name: input.project_name,
            file_count: input.files.len() as u32,
            scanned_at: input.generated_at,
            code_identity: input.code_identity,
            hash_algorithm: input.hash_algorithm,
        },
        // Filled in below, once the whole report exists and every span in it
        // can be counted.
        files: input.files,
        entities,
        edges: input.graph.edges().to_vec(),
        findings,
        metrics,
        run_order: {
            let order = input.graph.program_run_order();
            klew_model::RunOrder {
                bands: crate::bands::bands(&order.waves, &input.roles, &order.undetermined),
                waves: order.waves,
                undetermined: order.undetermined,
            }
        },
        deliverables: klew_graph::deliverables(input.graph, &input.roles),
        qc_coverage: klew_graph::qc_coverage(input.graph, &input.roles, &input.qc_scope),
        impact: klew_graph::impact(input.graph),
        reviews_unmatched: input.reviews_unmatched,
        diagnostics: input
            .graph
            .diagnostics()
            .iter()
            .cloned()
            .chain(input.extra_diagnostics)
            .collect(),
        config: input.config,
    };

    result.files = with_source(
        std::mem::take(&mut result.files),
        linked_files(&result),
        &input.sources,
        input.include_snippets,
    );
    result
}

/// Every file the report points at, from every kind of location it renders.
///
/// Not just the files with findings. The report links a line from six places —
/// a finding, a duplicated block, a `PROC COMPARE`, where a macro is defined,
/// an edge in the graph, a chain that breaks — and the first version of this
/// carried source for findings alone. The other five silently fell back to the
/// program's summary page: on a full-pipeline study fixture, 306 of 1,050
/// location links opened something that was not the code they named, and
/// each one looked like a working link until it was clicked.
fn linked_files(result: &AuditResult) -> HashSet<FileId> {
    let mut wanted = HashSet::new();
    let mut add = |span: &klew_model::SourceSpan| {
        wanted.insert(span.file);
    };

    for finding in &result.findings {
        finding.locations.iter().for_each(&mut add);
        finding.instances.iter().map(|i| &i.at).for_each(&mut add);
    }
    for group in &result.clones {
        group.occurrences.iter().for_each(&mut add);
    }
    for comparison in &result.comparisons {
        add(&comparison.at);
    }
    for entity in &result.entities {
        if let Some(span) = &entity.defined_at {
            add(span);
        }
    }
    for edge in &result.edges {
        add(&edge.at);
    }
    for deliverable in &result.deliverables {
        if let Some(break_point) = &deliverable.break_point {
            add(break_point);
        }
        for step in &deliverable.steps {
            if let Some(broken) = &step.broken {
                add(&broken.at);
            }
        }
    }
    wanted
}

/// Carries the text of every file the report links to.
///
/// Every location in the report is a path and a line number, and a line number
/// the reader cannot look at is a reference to evidence rather than the
/// evidence itself. It also fixes something a per-finding snippet cannot: a
/// finding aggregating nine duplicated blocks has one snippet, taken from the
/// first, and the other eight rows showed it too — nine rows, the same nine
/// lines. With the file present each occurrence renders its own.
///
/// Only files something links to, so the size of the report tracks what it has
/// to say rather than the size of the codebase. Nothing at all under
/// `--no-snippets`, which is the flag for a report that travels under looser
/// controls than the code it describes.
fn with_source(
    files: Vec<FileEntry>,
    wanted: HashSet<FileId>,
    sources: &HashMap<FileId, String>,
    include_snippets: bool,
) -> Vec<FileEntry> {
    if !include_snippets {
        return files;
    }

    files
        .into_iter()
        .map(|mut entry| {
            if wanted.contains(&entry.id) {
                entry.source = sources.get(&entry.id).cloned();
            }
            entry
        })
        .collect()
}

/// The lines around a finding, for a reader who cannot open the file.
///
/// Not every finding has any. A file on disk — an empty listing, a deliverable
/// that never arrived, a file nothing here builds — is a fact about a folder,
/// and the nearest line of code is a place to start looking rather than
/// evidence for the claim. Printed as a snippet it reads as the cause, which
/// is how "output/t_14_3_5_lbshift.lst is empty" came to be illustrated with
/// seven lines of `proc format`.
fn snippet_for(finding: &Finding, sources: &HashMap<FileId, String>) -> Option<String> {
    if matches!(
        finding.evidence,
        Evidence::EmptyArtifact { .. }
            | Evidence::MissingArtifact { .. }
            | Evidence::OrphanedArtifact { .. }
    ) {
        return None;
    }

    let span = finding.locations.first()?;
    let source = sources.get(&span.file)?;

    let first = span.line_start.saturating_sub(SNIPPET_CONTEXT).max(1);
    let last = span.line_end.saturating_add(SNIPPET_CONTEXT);

    let lines: Vec<String> = source
        .lines()
        .enumerate()
        .filter(|(index, _)| {
            let line = *index as u32 + 1;
            line >= first && line <= last
        })
        .map(|(index, text)| format!("{:>5} | {text}", index as u32 + 1))
        .collect();

    (!lines.is_empty()).then(|| lines.join("\n"))
}
