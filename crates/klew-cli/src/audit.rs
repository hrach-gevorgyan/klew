//! `klew audit` — the whole pipeline, end to end.

use std::{collections::HashMap, path::Path};

use klew_findings::{AnalysisContext, ProgramView, Thresholds};
use klew_graph::build as build_graph;
use klew_lexer::{lex, LexResult};
use klew_metrics::{analyse, modified_seconds};
use klew_model::{AuditResult, FileEntry, FileId};
use klew_report::{build as build_report, ReportInput};
use klew_sas::{ParsedFile, SourceFile};

use crate::{config::Config, discover::DiscoveredFile};

pub struct AuditOptions {
    pub include_snippets: bool,
    /// Unix seconds. Passed in so a run is reproducible and testable.
    pub now: i64,
    /// How each finding was dispositioned, from `klew-review.json`.
    pub reviews: crate::review::ReviewRecord,
    /// Where the run logs are, if Klew was given them. Optional: everything
    /// degrades to "no logs were provided", never to "no errors found".
    pub logs: Option<std::path::PathBuf>,
    /// Every non-SAS file found under the project, project-relative. Names
    /// and sizes only — nothing here is opened. Empty is a legitimate answer
    /// and means the study directory holds nothing but code.
    pub other_paths: Vec<String>,
}

/// Runs every phase over the discovered files and returns the report.
///
/// There are only two fatal errors in Klew and neither is here: by this point
/// the files have been read, and everything that follows produces a partial
/// result rather than failing.
pub fn run(
    root: &Path,
    files: &[DiscoveredFile],
    config: &Config,
    options: &AuditOptions,
) -> AuditResult {
    let lexed: Vec<LexResult> = files
        .iter()
        .enumerate()
        .map(|(index, file)| lex(FileId(index as u32), &file.bytes))
        .collect();

    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(index, (file, lexed))| SourceFile {
            file: FileId(index as u32),
            path: &file.path,
            lexed,
        })
        .collect();

    let extract_config = klew_sas::ExtractConfig {
        output_macros: config.output_macros.clone(),
    };
    let parsed: Vec<ParsedFile> = klew_sas::parse_project_with(&sources, &extract_config);

    let graph_inputs: Vec<klew_graph::ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(source, parsed)| klew_graph::ProgramInput {
            file: source.file,
            path: source.path,
            parsed,
        })
        .collect();
    let graph = build_graph(&graph_inputs);

    // Facts the graph cannot see. Whether a step sits inside a `%macro` or at
    // file level is block structure, and without it a macro library looks
    // exactly like a program that writes datasets.
    let mut facts = klew_graph::ProgramFacts::default();
    for (source, parsed) in sources.iter().zip(&parsed) {
        let Some(entity) = graph.find(
            klew_model::EntityKind::Program,
            &klew_sas::normalize_path(source.path),
        ) else {
            continue;
        };

        let mut has_top_level_step = false;
        for block in &parsed.blocks {
            match &block.kind {
                klew_sas::BlockKind::ProcStep { name } => {
                    has_top_level_step = true;
                    if name.eq_ignore_ascii_case("COMPARE") {
                        facts.runs_proc_compare.insert(entity.id);
                    }
                    if name.eq_ignore_ascii_case("FORMAT") {
                        facts.defines_formats.insert(entity.id);
                    }
                }
                klew_sas::BlockKind::DataStep => has_top_level_step = true,
                _ => {}
            }
        }

        // `PROC COMPARE` inside a macro body still means QC, so that scan is
        // separate from the top-level one above.
        if parsed
            .facts
            .iter()
            .any(|f| matches!(f, klew_sas::Fact::CallsMacro { name, .. } if name == "COMPARE"))
        {
            facts.runs_proc_compare.insert(entity.id);
        }

        if !has_top_level_step {
            facts.macro_only.insert(entity.id);
        }
    }

    let roles = klew_graph::classify(&graph, &config.roles, &facts);

    let metrics_config = config.metrics_config(options.now);
    let metric_inputs: Vec<klew_metrics::ProgramInput> = files
        .iter()
        .zip(&lexed)
        .zip(&parsed)
        .enumerate()
        .map(
            |(index, ((file, lexed), parsed))| klew_metrics::ProgramInput {
                file: FileId(index as u32),
                path: &file.path,
                lexed,
                parsed,
                // No date is not a failure: staleness is optional (C8).
                last_modified: modified_seconds(&root.join(&file.path)),
            },
        )
        .collect();
    let mut analysis = analyse(&metric_inputs, &graph, &metrics_config);

    /* A driver repeating itself is not duplicated code.
     *
     * `90_run_all.sas` is thirty `%include` lines with a header comment each,
     * and the detector found twenty-seven duplicated lines in it. Right about
     * the tokens, wrong about the meaning: repetition is the *form* of a
     * driver, the way a table of contents repeats. There is nothing to extract
     * and nothing to fix, so the finding could only ever be dismissed — and a
     * report whose largest duplication finding is always dismissed teaches a
     * reader to skim the ones that are not.
     *
     * Dropped here, once, so the rule and the report agree. Only groups that
     * are *entirely* inside drivers go: a driver sharing a block with a
     * production program is a different claim and still worth making.
     */
    let drivers: std::collections::BTreeSet<FileId> = files
        .iter()
        .enumerate()
        .filter(|(_, file)| {
            graph
                .find(
                    klew_model::EntityKind::Program,
                    &klew_sas::normalize_path(&file.path),
                )
                .and_then(|entity| roles.get(&entity.id))
                .is_some_and(|role| *role == klew_model::ProgramRole::Driver)
        })
        .map(|(index, _)| FileId(index as u32))
        .collect();

    analysis.clones.retain(|group| {
        !group
            .occurrences
            .iter()
            .all(|occurrence| drivers.contains(&occurrence.file))
    });

    let program_views: Vec<ProgramView> = files
        .iter()
        .zip(&lexed)
        .zip(&parsed)
        .enumerate()
        .filter_map(|(index, ((file, lexed), parsed))| {
            let entity = graph.find(
                klew_model::EntityKind::Program,
                &klew_sas::normalize_path(&file.path),
            )?;
            Some(ProgramView {
                file: FileId(index as u32),
                path: &file.path,
                lexed,
                parsed,
                entity: entity.id,
            })
        })
        .collect();

    // Optional input. Absent logs give an empty list, which the report reads
    // as "no logs were provided" — never as "no errors found".
    let program_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    let logs = options
        .logs
        .as_ref()
        .map(|dir| crate::logs::read_logs(dir, &program_paths, &config.log_ignores))
        .unwrap_or_default();

    // What the run left behind: logs, listings, deliverables. Names and
    // sizes, so a rule can ask whether a program has evidence it ran without
    // anything being opened.
    let artifacts =
        crate::artifacts::collect(root, &options.other_paths, &config.layout, &program_paths);

    let context = AnalysisContext {
        consumed_ignores: Default::default(),
        graph: &graph,
        programs: program_views,
        metrics: analysis.entity_metrics.iter().cloned().collect(),
        clones: &analysis.clones,
        thresholds: Thresholds(config.thresholds.clone()),
        disabled: config.disabled_rules.clone(),
        severity_overrides: config.severity_overrides.clone(),
        ignores: config.rule_ignores.clone(),
        logs: logs.clone(),
        artifacts: artifacts.clone(),
        layout: config.layout.clone(),
        now: options.now,
    };
    let (mut findings, checks) = klew_findings::evaluate_with_checks(&context);
    let comparisons = klew_findings::comparisons(&context);
    let independence = klew_findings::independence(&context);

    // Identity, review and comparison all key off the file table, so it is
    // built before the findings are annotated rather than after.
    let file_entries: Vec<FileEntry> = files
        .iter()
        .enumerate()
        .map(|(index, file)| FileEntry {
            id: FileId(index as u32),
            path: file.path.clone(),
            content_hash: crate::identity::content_hash(&file.bytes),
            // Filled in by the report for the files a finding points at, so
            // that carrying source is a decision made where the findings are
            // known rather than a copy of every file in the study.
            source: None,
        })
        .collect();

    let path_of = |id: FileId| {
        file_entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.path.as_str())
            .unwrap_or("")
    };

    for finding in &mut findings {
        let path = finding
            .locations
            .first()
            .map(|span| path_of(span.file))
            .unwrap_or("");
        finding.key = klew_model::Finding::key(finding.rule.as_str(), path, &finding.title);

        if let Some(review) = options.reviews.review_of(&finding.key) {
            finding.review = Some(review.clone());
        }

        // Every occurrence gets its own identity and its own disposition.
        // Nine duplicated blocks are nine pieces of work in nine files, closed
        // by different people on different days; one decision covering all of
        // them is not a decision anybody made.
        //
        // Keyed on the occurrence's own file and label, never its line, for
        // the same reason `Finding::key` is: an edit above it must not lose
        // what somebody decided about it.
        let rule = finding.rule.as_str().to_string();
        let title = finding.title.clone();
        for instance in &mut finding.instances {
            let where_it_is = path_of(instance.at.file);
            let what = if instance.label.trim().is_empty() {
                title.as_str()
            } else {
                instance.label.as_str()
            };
            instance.key = klew_model::Finding::key(&rule, where_it_is, what);
            instance.review = options.reviews.review_of(&instance.key).cloned();
        }
    }

    // A review entry that matches nothing is a small liability: either the
    // finding was fixed and the entry should go, or a rule changed underneath
    // it and the team believes something is closed that is no longer being
    // checked. Reported as a diagnostic so it travels in the report rather
    // than only appearing on someone's terminal.
    let live_keys: Vec<String> = findings.iter().map(|f| f.key.clone()).collect();
    let stale: Vec<String> = options
        .reviews
        .unmatched(&live_keys)
        .into_iter()
        .map(str::to_string)
        .collect();

    // Carried into the report as well as reported, because the report writes
    // the review record back out and can only write what it was given. Without
    // this, saving after a run that did not produce the matching finding would
    // hand back a file with those decisions deleted.
    let reviews_unmatched: Vec<klew_model::ReviewEntry> = stale
        .iter()
        .filter_map(|key| {
            options
                .reviews
                .review_of(key)
                .map(|review| klew_model::ReviewEntry {
                    key: key.clone(),
                    review: review.clone(),
                })
        })
        .collect();

    let source_text: HashMap<FileId, String> = lexed
        .iter()
        .enumerate()
        .map(|(index, lexed)| (FileId(index as u32), lexed.source.clone()))
        .collect();

    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());

    let identity: Vec<(String, String)> = file_entries
        .iter()
        .map(|entry| (entry.path.clone(), entry.content_hash.clone()))
        .collect();

    build_report(ReportInput {
        project_root: root.to_string_lossy().replace('\\', "/"),
        project_name: name,
        generated_at: options.now,
        code_identity: crate::identity::code_identity(&identity),
        hash_algorithm: crate::identity::ALGORITHM.to_string(),
        roles,
        qc_scope: config.qc_scope.clone(),
        checks,
        logs,
        artifacts,
        comparisons,
        independence,
        reviews_unmatched,
        extra_diagnostics: stale
            .iter()
            .map(|key| klew_model::ParseDiagnostic {
                file: FileId(0),
                span: None,
                kind: klew_model::DiagnosticKind::UnknownConstruct,
                message: format!(
                    "{}: the reviewed finding `{key}` no longer matches anything. \
                     Either it was fixed and the entry can go, or a rule changed \
                     and something you believe is closed is no longer checked.",
                    crate::review::FILE_NAME
                ),
            })
            .collect(),
        files: file_entries,
        graph: &graph,
        analysis: &analysis,
        findings,
        config: config.to_snapshot(!options.include_snippets),
        sources: source_text,
        include_snippets: options.include_snippets,
    })
}
