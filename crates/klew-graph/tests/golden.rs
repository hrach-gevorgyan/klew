//! The Phase 4 gate: the produced graph matches a hand-authored expected graph
//! exactly, including resolution levels.
//!
//! Exactly, in both directions. An entity or edge Klew produces that the file
//! does not list fails just as hard as one it misses — an invented edge is a
//! lineage claim about code that does not do that.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use klew_graph::{build, ProgramInput, ProjectGraph};
use klew_lexer::lex;
use klew_model::{FileId, Resolution};
use klew_sas::{parse_project, ParsedFile, SourceFile};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Expected {
    /// Optional so a project can assert entities and properties while its
    /// full edge list is still being hand-derived. A missing list is not
    /// checked -- the test says so in its name rather than passing quietly.
    #[serde(default)]
    entities: Option<Vec<ExpectedEntity>>,
    #[serde(default)]
    edges: Option<Vec<ExpectedEdge>>,
    #[serde(default)]
    properties: Option<Properties>,
}

#[derive(Debug, Deserialize)]
struct ExpectedEntity {
    kind: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct ExpectedEdge {
    from: String,
    kind: String,
    to: String,
    resolution: String,
}

#[derive(Debug, Deserialize)]
struct Properties {
    #[serde(default)]
    resolution_coverage: Option<f32>,
    #[serde(default)]
    acyclic: Option<bool>,
    #[serde(default)]
    cycles: Option<Vec<Vec<String>>>,
    #[serde(default)]
    lineage_backward_from: Option<LineageCheck>,
    #[serde(default)]
    lineage_forward_from: Option<LineageCheck>,
}

#[derive(Debug, Deserialize)]
struct LineageCheck {
    dataset: String,
    expect: Vec<String>,
}

fn project_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/projects")
        .join(name)
}

/// Every `.sas` file under the project, with its path relative to the project
/// root — that relative path is the program's identity in the graph.
fn collect(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();

        for path in paths {
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.extension().is_some_and(|e| e == "sas") {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                if let Ok(bytes) = fs::read(&path) {
                    out.push((relative, bytes));
                }
            }
        }
    }

    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

struct Project {
    graph: ProjectGraph,
}

fn build_project(name: &str) -> Project {
    let root = project_root(name);
    let files = collect(&root);

    let lexed: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();
    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, ((path, _), lexed))| SourceFile {
            file: FileId(i as u32),
            path,
            lexed,
        })
        .collect();
    let parsed: Vec<ParsedFile> = parse_project(&sources);

    let inputs: Vec<ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(source, file)| ProgramInput {
            file: source.file,
            path: source.path,
            parsed: file,
        })
        .collect();

    Project {
        graph: build(&inputs),
    }
}

fn load_expected(name: &str) -> Expected {
    let path = project_root(name).join("expected/graph.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn resolution_label(resolution: &Resolution) -> &'static str {
    match resolution {
        Resolution::Literal => "Literal",
        Resolution::ResolvedMacroVar { .. } => "ResolvedMacroVar",
        Resolution::PartiallyResolved { .. } => "PartiallyResolved",
        Resolution::Unresolvable { .. } => "Unresolvable",
    }
}

fn diff(label: &str, expected: &BTreeSet<String>, actual: &BTreeSet<String>) -> Option<String> {
    let missing: Vec<&String> = expected.difference(actual).collect();
    let invented: Vec<&String> = actual.difference(expected).collect();
    if missing.is_empty() && invented.is_empty() {
        return None;
    }
    Some(format!(
        "\n  {label}\n    missing ({}):\n{}\n    invented ({}):\n{}",
        missing.len(),
        missing
            .iter()
            .map(|m| format!("      {m}"))
            .collect::<Vec<_>>()
            .join("\n"),
        invented.len(),
        invented
            .iter()
            .map(|m| format!("      {m}"))
            .collect::<Vec<_>>()
            .join("\n"),
    ))
}

fn check_project(name: &str) {
    let project = build_project(name);
    let expected = load_expected(name);
    let graph = &project.graph;

    let mut failures = Vec::new();

    if let Some(expected_entities) = &expected.entities {
        let expected_entities: BTreeSet<String> = expected_entities
            .iter()
            .map(|e| format!("{} {}", e.kind, e.name))
            .collect();
        let actual_entities: BTreeSet<String> = graph
            .entities()
            .iter()
            .map(|e| format!("{:?} {}", e.kind, e.name))
            .collect();

        if let Some(report) = diff("entities", &expected_entities, &actual_entities) {
            failures.push(report);
        }
    }

    if let Some(expected_edges) = &expected.edges {
        let expected_edges: BTreeSet<String> = expected_edges
            .iter()
            .map(|e| format!("{} -{}-> {} [{}]", e.from, e.kind, e.to, e.resolution))
            .collect();
        let actual_edges: BTreeSet<String> = graph
            .edges()
            .iter()
            .map(|e| {
                let from = graph.entity(e.from).map(|x| x.name.as_str()).unwrap_or("?");
                let to = graph.entity(e.to).map(|x| x.name.as_str()).unwrap_or("?");
                format!(
                    "{from} -{:?}-> {to} [{}]",
                    e.kind,
                    resolution_label(&e.resolution)
                )
            })
            .collect();

        if let Some(report) = diff("edges", &expected_edges, &actual_edges) {
            failures.push(report);
        }
    }

    if let Some(properties) = &expected.properties {
        if let Some(coverage) = properties.resolution_coverage {
            let actual = graph.resolution_coverage().unwrap_or(0.0);
            if (actual - coverage).abs() > 0.005 {
                failures.push(format!(
                    "\n  resolution_coverage: expected {coverage:.3}, got {actual:.3}"
                ));
            }
        }
        if let Some(acyclic) = properties.acyclic {
            let actual = graph.topological_order().is_some();
            if actual != acyclic {
                failures.push(format!("\n  acyclic: expected {acyclic}, got {actual}"));
            }
        }
        if let Some(cycles) = &properties.cycles {
            let actual: Vec<Vec<String>> = graph
                .cycles()
                .iter()
                .map(|component| {
                    let mut names: Vec<String> = component
                        .iter()
                        .filter_map(|id| graph.entity(*id))
                        .map(|e| e.name.clone())
                        .collect();
                    names.sort();
                    names
                })
                .collect();
            let mut expected_sorted = cycles.clone();
            for component in &mut expected_sorted {
                component.sort();
            }
            if actual != expected_sorted {
                failures.push(format!(
                    "\n  cycles: expected {expected_sorted:?}, got {actual:?}"
                ));
            }
        }
        for (direction, lineage) in [
            ("backward", &properties.lineage_backward_from),
            ("forward", &properties.lineage_forward_from),
        ] {
            let Some(lineage) = lineage else { continue };
            let Some(dataset) = graph.find(klew_model::EntityKind::Dataset, &lineage.dataset)
            else {
                panic!("{name}: {} is not in the graph at all", lineage.dataset);
            };
            let traced = if direction == "backward" {
                graph.lineage_backward(dataset.id)
            } else {
                graph.lineage_forward(dataset.id)
            };
            let actual: BTreeSet<String> = traced
                .iter()
                .filter_map(|id| graph.entity(*id))
                .map(|e| e.name.clone())
                .collect();
            let expected_set: BTreeSet<String> = lineage.expect.iter().cloned().collect();
            if let Some(report) = diff(
                &format!("lineage {direction} from {}", lineage.dataset),
                &expected_set,
                &actual,
            ) {
                failures.push(report);
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{name} does not match its hand-authored expected graph:{}",
        failures.join("")
    );
}

#[test]
fn simple_study_matches_its_golden_graph() {
    check_project("simple_study");
}

#[test]
fn clean_study_matches_its_golden_graph() {
    check_project("clean_study");
}

#[test]
fn broken_study_survives_and_matches_its_golden_graph() {
    check_project("broken_study");
}

#[test]
fn def002_study_matches_its_golden_graph() {
    check_project("def002_study");
}

#[test]
fn def002_study_has_no_diagnostic_beyond_its_two_deliberate_ones() {
    // The point of this fixture: a macro definition nested mid-statement
    // (03_sdtm_lb.sas) must not produce MissingStepTerminator or "no open
    // macro" diagnostics - if the fix in structure.rs ever regresses, this
    // is where it would show up first, before the graph even disagrees.
    let root = project_root("def002_study");
    let files = collect(&root);
    let lexed: Vec<_> = files
        .iter()
        .enumerate()
        .map(|(i, (_, bytes))| lex(FileId(i as u32), bytes))
        .collect();
    let sources: Vec<SourceFile> = files
        .iter()
        .zip(&lexed)
        .enumerate()
        .map(|(i, ((path, _), lexed))| SourceFile {
            file: FileId(i as u32),
            path,
            lexed,
        })
        .collect();
    let parsed: Vec<ParsedFile> = parse_project(&sources);

    let messages: Vec<String> = parsed
        .iter()
        .flat_map(|p| p.diagnostics.iter().map(|d| d.message.clone()))
        .collect();

    assert_eq!(
        messages,
        vec![
            "PROC DATASETS `modify` names members Klew does not yet model: modify &ds".to_string(),
            "`quit` with no open step".to_string(),
        ],
        "only the two deliberate diagnostics (11_adam_adae.sas's redundant \
         QUIT, m_util.sas's PROC DATASETS MODIFY) - anything else means a \
         structural pattern in this fixture broke something"
    );
}
