//! Assembling `AuditResult` — the versioned contract (`CONSTRAINTS.md` C9).

use std::collections::HashMap;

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
    /// Notes from outside the graph — currently baseline acceptances that
    /// matched nothing. Carried in the report so they reach the reader rather
    /// than scrolling past on a terminal.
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

    AuditResult {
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
        diagnostics: input
            .graph
            .diagnostics()
            .iter()
            .cloned()
            .chain(input.extra_diagnostics)
            .collect(),
        config: input.config,
    }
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
            | Evidence::OrphanedOutput { .. }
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
