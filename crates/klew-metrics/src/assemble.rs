//! Putting the pieces together: per-entity metrics and the project roll-up.

use std::collections::HashMap;

use klew_graph::ProjectGraph;
use klew_lexer::LexResult;
use klew_model::{
    EntityId, EntityKind, EntityMetrics, FileId, ProjectMetrics, Resolution, RiskScore,
};
use klew_sas::{normalize_path, Block, BlockKind, ParsedFile};

use crate::{
    counts::{
        cyclomatic_complexity, hardcoded_paths, line_counts, max_nesting_depth, with_header_comment,
    },
    duplication::{duplicated_tokens, find_clones, CloneGroup, CloneUnit},
    risk::{score, RiskInputs, RiskThresholds, RiskWeights},
};

/// One program, with everything the metrics need.
#[derive(Debug, Clone, Copy)]
pub struct ProgramInput<'a> {
    pub file: FileId,
    pub path: &'a str,
    pub lexed: &'a LexResult,
    pub parsed: &'a ParsedFile,
    /// Unix seconds. `None` where the filesystem could not tell us, which
    /// happens and must not fail the run (`CONSTRAINTS.md` C8).
    pub last_modified: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct MetricsConfig {
    pub weights: RiskWeights,
    pub thresholds: RiskThresholds,
    pub duplication_min_tokens: usize,
    /// Passed in rather than read from the clock, so a run is reproducible and
    /// a test can pin the age of a file.
    pub now: i64,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        MetricsConfig {
            weights: RiskWeights::from([
                ("complexity".to_string(), 0.25),
                ("fan_in".to_string(), 0.20),
                ("unresolvable_refs".to_string(), 0.20),
                ("documentation".to_string(), 0.15),
                ("duplication".to_string(), 0.10),
                ("staleness".to_string(), 0.10),
            ]),
            thresholds: RiskThresholds::default(),
            duplication_min_tokens: 50,
            now: 0,
        }
    }
}

#[derive(Debug)]
pub struct ProjectAnalysis {
    pub entity_metrics: Vec<(EntityId, EntityMetrics)>,
    pub clones: Vec<CloneGroup>,
    pub project: ProjectMetrics,
}

/// Computes metrics for every program and macro in the project.
pub fn analyse(
    programs: &[ProgramInput],
    graph: &ProjectGraph,
    config: &MetricsConfig,
) -> ProjectAnalysis {
    let units: Vec<CloneUnit> = programs
        .iter()
        .map(|program| CloneUnit {
            file: program.file,
            lexed: program.lexed,
        })
        .collect();
    let clones = find_clones(&units, config.duplication_min_tokens);
    let duplicated = duplicated_tokens(&clones);

    let mut entity_metrics: Vec<(EntityId, EntityMetrics)> = Vec::new();
    let mut total_loc = 0u32;
    let mut total_tokens = 0usize;

    for program in programs {
        let significant = program
            .lexed
            .tokens
            .iter()
            .filter(|t| !t.is_trivia())
            .count();
        total_tokens += significant;

        let Some(entity) = graph.find(EntityKind::Program, &normalize_path(program.path)) else {
            continue;
        };

        let duplicated_ratio = ratio_of(
            duplicated.get(&program.file).copied().unwrap_or(0),
            significant,
        );

        let metrics = measure(
            &program.lexed.tokens,
            &program.lexed.source,
            entity.id,
            graph,
            None,
            program.last_modified,
            duplicated_ratio,
            config,
        );

        total_loc += metrics.loc;
        entity_metrics.push((entity.id, metrics));

        // Macros defined in this file get their own metrics, over their own
        // token range — a 400-line program containing one 300-line macro is
        // two different maintenance problems.
        for block in macro_blocks(&program.parsed.blocks) {
            let BlockKind::MacroDef { name, params } = &block.kind else {
                continue;
            };
            let Some(macro_entity) = graph.find(EntityKind::Macro, name) else {
                continue;
            };
            // A macro is documented above `%macro`, not inside it. Without
            // this every well-commented macro measured zero comment lines and
            // took the full documentation penalty in its risk score.
            let start = with_header_comment(&program.lexed.tokens, block.tokens.start as usize);
            let range = start..(block.tokens.end as usize).min(program.lexed.tokens.len());
            let Some(tokens) = program.lexed.tokens.get(range) else {
                continue;
            };

            let metrics = measure(
                tokens,
                &program.lexed.source,
                macro_entity.id,
                graph,
                Some(params.len() as u32),
                program.last_modified,
                duplicated_ratio,
                config,
            );
            entity_metrics.push((macro_entity.id, metrics));
        }
    }

    let duplicated_total: usize = duplicated.values().sum();

    let project = ProjectMetrics {
        total_loc,
        program_count: count_kind(graph, EntityKind::Program),
        macro_count: count_kind(graph, EntityKind::Macro),
        dataset_count: count_kind(graph, EntityKind::Dataset),
        // Findings are Phase 6; these stay empty rather than being invented.
        // klew-report fills them in once the rules have run.
        findings_by_severity: Default::default(),
        findings_by_category: Default::default(),
        open_problem_count: 0,
        accepted_count: 0,
        limitation_count: 0,
        duplication_ratio: ratio_of(duplicated_total, total_tokens),
        resolution_coverage: graph.resolution_coverage().unwrap_or(0.0),
        permanent_dataset_count: count_datasets(graph, true),
        work_dataset_count: count_datasets(graph, false),
        step_census: step_census(programs),
    };

    ProjectAnalysis {
        entity_metrics,
        clones,
        project,
    }
}

#[allow(clippy::too_many_arguments)] // Every argument is a distinct input to
                                     // the score; bundling them into a struct
                                     // would only move the list.
fn measure(
    tokens: &[klew_lexer::Token],
    source: &str,
    entity: EntityId,
    graph: &ProjectGraph,
    macro_param_count: Option<u32>,
    last_modified: Option<i64>,
    duplicated_ratio: f32,
    config: &MetricsConfig,
) -> EntityMetrics {
    let lines = line_counts(tokens);
    let complexity = cyclomatic_complexity(tokens, source);
    let fan_in = graph.fan_in(entity);
    let unresolvable = unresolvable_refs(graph, entity);

    let age_days = last_modified.map(|modified| {
        let seconds = (config.now - modified).max(0) as f32;
        seconds / 86_400.0
    });

    let risk: RiskScore = score(
        &RiskInputs {
            complexity,
            fan_in,
            comment_ratio: lines.comment_ratio(),
            duplicated_ratio,
            unresolvable_refs: unresolvable,
            age_days,
        },
        &config.weights,
        &config.thresholds,
    );

    EntityMetrics {
        loc: lines.loc,
        effective_loc: lines.effective_loc,
        comment_lines: lines.comment_lines,
        comment_ratio: lines.comment_ratio(),
        cyclomatic_complexity: complexity,
        max_nesting_depth: max_nesting_depth(tokens, source),
        macro_param_count,
        hardcoded_literals: hardcoded_paths(tokens, source),
        fan_in,
        fan_out: graph.fan_out(entity),
        unresolvable_ref_count: unresolvable,
        last_modified,
        risk,
    }
}

/// References from this entity that Klew could not verify — the count that
/// makes `TRACE001` a score and not just a list.
fn unresolvable_refs(graph: &ProjectGraph, entity: EntityId) -> u32 {
    graph
        .edges()
        .iter()
        .filter(|edge| edge.from == entity)
        .filter(|edge| {
            matches!(
                edge.resolution,
                Resolution::Unresolvable { .. } | Resolution::PartiallyResolved { .. }
            )
        })
        .count() as u32
}

fn macro_blocks(blocks: &[Block]) -> Vec<&Block> {
    let mut out = Vec::new();
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
        for block in blocks {
            if matches!(block.kind, BlockKind::MacroDef { .. }) {
                out.push(block);
            }
            walk(&block.children, out);
        }
    }
    walk(blocks, &mut out);
    out
}

/// `DATA` and each `PROC` by name, across every program.
///
/// Counted from blocks rather than tokens, so a `proc sql` inside a macro body
/// counts once and the word "proc" in a comment counts not at all. Macro
/// bodies are included: a step is a step wherever it is written.
fn step_census(programs: &[ProgramInput]) -> std::collections::BTreeMap<String, u32> {
    let mut census: std::collections::BTreeMap<String, u32> = Default::default();

    fn walk(blocks: &[Block], census: &mut std::collections::BTreeMap<String, u32>) {
        for block in blocks {
            match &block.kind {
                BlockKind::DataStep => *census.entry("DATA".to_string()).or_default() += 1,
                BlockKind::ProcStep { name } if !name.is_empty() => {
                    *census.entry(format!("PROC {name}")).or_default() += 1;
                }
                _ => {}
            }
            walk(&block.children, census);
        }
    }

    for program in programs {
        walk(&program.parsed.blocks, &mut census);
    }
    census
}

/// Datasets in a permanent library, or in `WORK`.
///
/// Reported apart because one total covering both is a figure nobody
/// recognises — a lead means the permanent ones (D031).
fn count_datasets(graph: &ProjectGraph, permanent: bool) -> u32 {
    graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Dataset && !e.is_synthetic)
        .filter(|e| e.name.starts_with("WORK.") != permanent)
        .count() as u32
}

/// Counts what a person would count. Placeholders Klew invented for
/// unresolvable references are excluded — they are graph machinery, and
/// counting them reported 176 datasets in a study that has about sixty (D031).
fn count_kind(graph: &ProjectGraph, kind: EntityKind) -> u32 {
    graph
        .entities()
        .iter()
        .filter(|e| e.kind == kind && !e.is_synthetic)
        .count() as u32
}

fn ratio_of(part: usize, whole: usize) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    (part as f32 / whole as f32).clamp(0.0, 1.0)
}

/// Reads a file's modification time as Unix seconds, or `None` when the
/// platform will not say. Never an error: staleness is optional (C8).
pub fn modified_seconds(path: &std::path::Path) -> Option<i64> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    let since_epoch = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    i64::try_from(since_epoch).ok()
}

/// Map from `FileId` to the metrics of its program entity, for callers that
/// want to look a file up directly.
pub fn by_file(
    programs: &[ProgramInput],
    graph: &ProjectGraph,
    metrics: &[(EntityId, EntityMetrics)],
) -> HashMap<FileId, EntityMetrics> {
    let lookup: HashMap<EntityId, &EntityMetrics> =
        metrics.iter().map(|(id, m)| (*id, m)).collect();

    programs
        .iter()
        .filter_map(|program| {
            let entity = graph.find(EntityKind::Program, &normalize_path(program.path))?;
            let metrics = lookup.get(&entity.id)?;
            Some((program.file, (*metrics).clone()))
        })
        .collect()
}
