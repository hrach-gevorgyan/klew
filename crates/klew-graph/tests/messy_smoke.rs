//! messy_study is the project include-following was built for: a shared macro
//! library, a circular include, and six call sites of one macro. This is not a
//! golden graph — it is a check that the design holds up at realistic scale.

use std::{collections::BTreeSet, fs, path::PathBuf};

use klew_graph::{build, ProgramInput};
use klew_lexer::lex;
use klew_model::{EntityKind, FileId, Resolution};
use klew_sas::{parse_project, ParsedFile, SourceFile};

fn messy() -> klew_graph::ProjectGraph {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/projects/messy_study");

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
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace(char::from(92), "/");
                if let Ok(bytes) = fs::read(&path) {
                    out.push((relative, bytes));
                }
            }
        }
    }

    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    assert!(files.len() > 20, "expected the whole project");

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
        .map(|(s, p)| ProgramInput {
            file: s.file,
            path: s.path,
            parsed: p,
        })
        .collect();

    build(&inputs)
}

#[test]
fn the_circular_include_is_found() {
    let graph = messy();
    let cycles: Vec<Vec<String>> = graph
        .cycles()
        .iter()
        .map(|c| {
            let mut names: Vec<String> = c
                .iter()
                .filter_map(|id| graph.entity(*id))
                .map(|e| e.name.clone())
                .collect();
            names.sort();
            names
        })
        .collect();

    assert!(
        cycles
            .iter()
            .any(|c| c.iter().any(|n| n.contains("MSTD_SETUP"))
                && c.iter().any(|n| n.contains("MSTD_UTIL"))),
        "mstd_setup and mstd_util include each other: {cycles:?}"
    );
}

#[test]
fn the_shared_macro_binds_at_every_call_site() {
    // %derive_flags is called from four programs with different arguments.
    // Before include-following, none of those writes existed.
    let graph = messy();
    let datasets: BTreeSet<&str> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Dataset)
        .map(|e| e.name.as_str())
        .collect();

    for expected in ["ADAM.ADSL", "ADAM.ADAE", "ADAM.ADVS", "ADAM.ADLB"] {
        assert!(
            datasets.contains(expected),
            "{expected} is written through %derive_flags: {datasets:?}"
        );
    }
}

#[test]
fn the_high_fan_in_dataset_is_visible() {
    let graph = messy();
    let adsl = graph
        .find(EntityKind::Dataset, "ADAM.ADSL")
        .expect("ADAM.ADSL missing");
    assert!(
        graph.fan_in(adsl.id) >= 4,
        "ADSL is read across the study; fan-in was {}",
        graph.fan_in(adsl.id)
    );
}

#[test]
fn runtime_named_datasets_stay_unresolved_and_do_not_merge() {
    let graph = messy();
    let unresolved: Vec<&str> = graph
        .entities()
        .iter()
        .filter(|e| matches!(e.resolution, Resolution::Unresolvable { .. }))
        .map(|e| e.name.as_str())
        .collect();

    assert!(
        !unresolved.is_empty(),
        "09_adam_adtte takes its names from a control table"
    );
    let unique: BTreeSet<&&str> = unresolved.iter().collect();
    assert_eq!(
        unique.len(),
        unresolved.len(),
        "location keying prevents merging"
    );
}

#[test]
fn the_whole_project_produces_a_graph_and_diagnostics() {
    let graph = messy();
    assert!(graph.entities().len() > 40);
    assert!(
        !graph.diagnostics().is_empty(),
        "messy code has things to report"
    );

    let coverage = graph.resolution_coverage().expect("references exist");
    println!(
        "messy_study: {} entities, {} edges, {} diagnostics, resolution coverage {:.1}%",
        graph.entities().len(),
        graph.edges().len(),
        graph.diagnostics().len(),
        coverage * 100.0
    );
}
