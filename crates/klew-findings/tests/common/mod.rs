#![allow(dead_code)] // Shared by several test binaries; each uses a subset.

//! Assembles the whole pipeline over a fixture project, so the rule tests
//! exercise what a real run produces rather than a hand-built context.

use std::{collections::HashMap, fs, path::PathBuf};

use klew_findings::{AnalysisContext, ProgramView, Thresholds};
use klew_graph::{build, ProjectGraph};
use klew_lexer::{lex, LexResult};
use klew_metrics::{analyse, CloneGroup, MetricsConfig, ProjectAnalysis};
use klew_model::{FileId, Finding};
use klew_sas::{parse_project, ParsedFile, SourceFile};

pub struct Project {
    /// The clock the run used, so rules that measure age see the same one the
    /// metrics did.
    pub now: i64,
    pub paths: Vec<String>,
    pub lexed: Vec<LexResult>,
    pub parsed: Vec<ParsedFile>,
    pub graph: ProjectGraph,
    pub analysis: ProjectAnalysis,
}

pub fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Loads a directory of `.sas` files as a project.
pub fn load_dir(root: &PathBuf, last_modified: Option<i64>, now: i64) -> Project {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    walk(root, root, &mut files);
    load_files(files, last_modified, now)
}

/// Builds a project from files already in memory.
///
/// The rule-fixture tests use this rather than staging anything on disk: they
/// run in parallel, and a shared scratch directory made them race — one test
/// deleting the staging folder while another read it, which showed up as
/// different rules "not firing" on each run.
pub fn load_files(files: Vec<(String, Vec<u8>)>, last_modified: Option<i64>, now: i64) -> Project {
    let lexed: Vec<LexResult> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();
    let paths: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();

    let sources: Vec<SourceFile> = paths
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, (path, lexed))| SourceFile {
            file: FileId(i as u32),
            path,
            lexed,
        })
        .collect();
    let parsed = parse_project(&sources);

    let graph_inputs: Vec<klew_graph::ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(s, p)| klew_graph::ProgramInput {
            file: s.file,
            path: s.path,
            parsed: p,
        })
        .collect();
    let graph = build(&graph_inputs);

    let metric_inputs: Vec<klew_metrics::ProgramInput> = paths
        .iter()
        .zip(&lexed)
        .zip(&parsed)
        .enumerate()
        .map(|(i, ((path, lexed), parsed))| klew_metrics::ProgramInput {
            file: FileId(i as u32),
            path,
            lexed,
            parsed,
            last_modified,
        })
        .collect();
    let analysis = analyse(
        &metric_inputs,
        &graph,
        &MetricsConfig {
            now,
            ..MetricsConfig::default()
        },
    );

    Project {
        now,
        paths,
        lexed,
        parsed,
        graph,
        analysis,
    }
}

pub fn load(name: &str) -> Project {
    load_dir(&fixtures_root().join("projects").join(name), Some(0), 0)
}

/// Runs every enabled rule over a project.
pub fn findings(project: &Project) -> Vec<Finding> {
    findings_with(project, Thresholds::default(), Vec::new())
}

pub fn findings_with(
    project: &Project,
    thresholds: Thresholds,
    disabled: Vec<String>,
) -> Vec<Finding> {
    let context = context_for(project, thresholds, disabled);
    klew_findings::evaluate(&context)
}

pub fn context_for<'a>(
    project: &'a Project,
    thresholds: Thresholds,
    disabled: Vec<String>,
) -> AnalysisContext<'a> {
    let programs: Vec<ProgramView> = project
        .paths
        .iter()
        .zip(&project.lexed)
        .zip(&project.parsed)
        .enumerate()
        .filter_map(|(i, ((path, lexed), parsed))| {
            let entity = project.graph.find(
                klew_model::EntityKind::Program,
                &klew_sas::normalize_path(path),
            )?;
            Some(ProgramView {
                file: FileId(i as u32),
                path,
                lexed,
                parsed,
                entity: entity.id,
            })
        })
        .collect();

    let metrics: HashMap<_, _> = project.analysis.entity_metrics.iter().cloned().collect();

    AnalysisContext {
        consumed_ignores: Default::default(),
        graph: &project.graph,
        programs,
        metrics,
        clones: &project.analysis.clones,
        thresholds,
        disabled,
        severity_overrides: Default::default(),
        ignores: Default::default(),
        // No logs in the rule fixtures: the LOG family is covered end to end
        // by klew-cli/tests/logs.rs, which has real ones.
        logs: Vec::new(),
        // Unknown by default, which is how a project with no klew.toml and an
        // unrecognised structure is analysed. Tests about a specific layout
        // set it explicitly.
        artifacts: Vec::new(),
        layout: Default::default(),
        now: project.now,
    }
}

pub fn clones_of(project: &Project) -> &[CloneGroup] {
    &project.analysis.clones
}

/// Findings for one rule only.
pub fn only(findings: &[Finding], rule: &str) -> Vec<Finding> {
    findings
        .iter()
        .filter(|f| f.rule.as_str() == rule)
        .cloned()
        .collect()
}

fn walk(dir: &PathBuf, root: &PathBuf, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        if path.is_dir() {
            walk(&path, root, out);
        } else if path.extension().is_some_and(|e| e == "sas") {
            if let Ok(bytes) = fs::read(&path) {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace(char::from(92), "/");
                out.push((relative, bytes));
            }
        }
    }
}
