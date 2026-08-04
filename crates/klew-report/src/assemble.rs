//! Assembling `AuditResult` — the versioned contract (`CONSTRAINTS.md` C9).

use std::collections::HashMap;

use klew_graph::ProjectGraph;
use klew_metrics::ProjectAnalysis;
use klew_model::{
    AuditResult, ConfigSnapshot, Entity, FileEntry, FileId, Finding, ProjectMeta, ProjectMetrics,
    SCHEMA_VERSION,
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

    let mut metrics: ProjectMetrics = input.analysis.project.clone();
    metrics.findings_by_severity = klew_findings::count_by_severity(&findings);
    metrics.findings_by_category = klew_findings::count_by_category(&findings);
    // Cost of the work still outstanding. Counting accepted findings would
    // mean a team's estimate never falls as they review, which makes the
    // number useless for planning.
    let open: Vec<Finding> = findings
        .iter()
        .filter(|f| {
            f.kind != klew_model::FindingKind::Limitation
                && f.status != klew_model::FindingStatus::Accepted
        })
        .cloned()
        .collect();
    metrics.open_problem_count = open.len() as u32;
    metrics.accepted_count = findings
        .iter()
        .filter(|f| f.status == klew_model::FindingStatus::Accepted)
        .count() as u32;
    metrics.limitation_count = findings
        .iter()
        .filter(|f| f.kind == klew_model::FindingKind::Limitation)
        .count() as u32;

    AuditResult {
        checks: input.checks,
        logs: input.logs,
        artifacts: input.artifacts,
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
fn snippet_for(finding: &Finding, sources: &HashMap<FileId, String>) -> Option<String> {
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
