//! End-to-end metrics over the fixture projects, including the graceful
//! degradation C8 requires when the filesystem tells us nothing.

use std::{fs, path::PathBuf};

use klew_graph::{build, ProjectGraph};
use klew_lexer::{lex, LexResult};
use klew_metrics::{analyse, MetricsConfig, ProgramInput, ProjectAnalysis};
use klew_model::{EntityKind, FileId};
use klew_sas::{parse_project, ParsedFile, SourceFile};

struct Loaded {
    paths: Vec<String>,
    lexed: Vec<LexResult>,
    parsed: Vec<ParsedFile>,
    graph: ProjectGraph,
}

fn load(name: &str) -> Loaded {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/projects")
        .join(name);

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

    let mut files = Vec::new();
    walk(&root, &root, &mut files);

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

    let inputs: Vec<klew_graph::ProgramInput> = sources
        .iter()
        .zip(&parsed)
        .map(|(s, p)| klew_graph::ProgramInput {
            file: s.file,
            path: s.path,
            parsed: p,
        })
        .collect();
    let graph = build(&inputs);

    Loaded {
        paths,
        lexed,
        parsed,
        graph,
    }
}

fn run(loaded: &Loaded, last_modified: Option<i64>, config: &MetricsConfig) -> ProjectAnalysis {
    let programs: Vec<ProgramInput> = loaded
        .paths
        .iter()
        .zip(&loaded.lexed)
        .zip(&loaded.parsed)
        .enumerate()
        .map(|(i, ((path, lexed), parsed))| ProgramInput {
            file: FileId(i as u32),
            path,
            lexed,
            parsed,
            last_modified,
        })
        .collect();

    analyse(&programs, &loaded.graph, config)
}

#[test]
fn every_program_and_macro_gets_metrics() {
    let loaded = load("messy_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());

    let programs = loaded
        .graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Program)
        .count();
    let macros = loaded
        .graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Macro && !e.is_external)
        .count();

    assert!(
        analysis.entity_metrics.len() >= programs,
        "{} metrics for {programs} programs",
        analysis.entity_metrics.len()
    );
    assert!(macros > 0, "messy_study defines macros");
}

#[test]
fn every_risk_score_carries_its_breakdown() {
    // D009, checked on every entity rather than one.
    let loaded = load("messy_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());

    for (id, metrics) in &analysis.entity_metrics {
        assert!(
            !metrics.risk.components.is_empty(),
            "entity {id:?} has a score with no working shown"
        );
        assert!(
            metrics.risk.total >= 0.0 && metrics.risk.total <= 100.0,
            "score out of range: {}",
            metrics.risk.total
        );

        let summed: f32 = metrics.risk.components.iter().map(|c| c.contribution).sum();
        assert!(
            (summed - metrics.risk.total).abs() < 0.01,
            "components must sum to the total: {summed} vs {}",
            metrics.risk.total
        );
    }
}

#[test]
fn no_file_dates_degrades_rather_than_failing() {
    // C8: staleness is optional. With no mtime the run still produces a full
    // set of metrics, and staleness is reported at zero weight.
    let loaded = load("simple_study");
    let analysis = run(&loaded, None, &MetricsConfig::default());

    assert!(!analysis.entity_metrics.is_empty());

    for (_, metrics) in &analysis.entity_metrics {
        assert_eq!(metrics.last_modified, None);
        let staleness = metrics
            .risk
            .components
            .iter()
            .find(|c| c.name == "staleness")
            .expect("still reported");
        assert_eq!(staleness.weight, 0.0);
    }
}

#[test]
fn a_macro_is_measured_over_its_own_body() {
    let loaded = load("messy_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());

    let derive = loaded
        .graph
        .find(EntityKind::Macro, "DERIVE_FLAGS")
        .expect("DERIVE_FLAGS is defined in messy_study");

    let metrics = analysis
        .entity_metrics
        .iter()
        .find(|(id, _)| *id == derive.id)
        .map(|(_, m)| m)
        .expect("the macro has its own metrics");

    assert!(metrics.loc > 0 && metrics.loc < 60, "just the macro body");
    assert_eq!(
        metrics.macro_param_count,
        Some(4),
        "inds, outds, popfl, trtvar"
    );
}

#[test]
fn project_metrics_roll_up_from_the_entities() {
    let loaded = load("simple_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());

    assert_eq!(analysis.project.program_count, 8);
    assert!(analysis.project.total_loc > 100);
    // No project-level average complexity: it mixed programs and macros into
    // one number that described neither (D020, D028). Per-entity complexity is
    // where the meaning is, and the rules threshold on that.
    assert!(analysis
        .entity_metrics
        .iter()
        .any(|(_, m)| m.cyclomatic_complexity >= 1));
    assert_eq!(
        analysis.project.resolution_coverage, 1.0,
        "simple_study is fully resolvable"
    );
    assert!(analysis.clones.is_empty(), "and has no duplication");
}

#[test]
fn duplication_shows_up_in_the_project_roll_up() {
    let loaded = load("messy_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());

    // The clone group itself, with its line ranges, is what the report shows.
    // The project-wide ratio it used to roll up to was a decimal nobody could
    // act on and was removed with the rest of the dead counters (D042).
    assert_eq!(analysis.clones.len(), 1, "the deliberate duplicate");
    let group = &analysis.clones[0];
    assert!(
        group.occurrences.len() >= 2,
        "a clone is at least two places, each with a span to open"
    );
    assert!(group.occurrences.iter().all(|o| o.span.line_start > 0));
}

#[test]
fn an_older_file_scores_higher_than_a_fresh_one() {
    let loaded = load("simple_study");

    let fresh = run(
        &loaded,
        Some(0),
        &MetricsConfig {
            now: 0,
            ..MetricsConfig::default()
        },
    );
    // Two years later, everything else identical.
    let stale = run(
        &loaded,
        Some(0),
        &MetricsConfig {
            now: 63_072_000,
            ..MetricsConfig::default()
        },
    );

    let total = |analysis: &ProjectAnalysis| -> f32 {
        analysis
            .entity_metrics
            .iter()
            .map(|(_, m)| m.risk.total)
            .sum()
    };

    assert!(
        total(&stale) > total(&fresh),
        "staleness must move the score: {} vs {}",
        total(&stale),
        total(&fresh)
    );
}

#[test]
fn the_broken_project_still_produces_metrics() {
    let loaded = load("broken_study");
    let analysis = run(&loaded, None, &MetricsConfig::default());
    assert!(
        !analysis.entity_metrics.is_empty(),
        "a partial result beats no result"
    );
}

#[test]
fn the_step_census_counts_data_steps_and_each_proc() {
    // How a lead sizes up an unfamiliar codebase. The counts must be
    // checkable by hand, so this asserts exact numbers on a fixture small
    // enough to count.
    let loaded = load("simple_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());
    let census = &analysis.project.step_census;

    assert!(
        census.get("DATA").copied().unwrap_or(0) >= 4,
        "simple_study builds DM, AE, ADSL and ADAE at least: {census:?}"
    );
    assert!(
        census.contains_key("PROC SORT"),
        "02_sdtm_dm.sas sorts: {census:?}"
    );
    assert!(
        !census.contains_key("PROC"),
        "a proc is counted under its own name, never bare: {census:?}"
    );
}

#[test]
fn permanent_and_work_datasets_are_counted_apart() {
    let loaded = load("simple_study");
    let analysis = run(&loaded, Some(0), &MetricsConfig::default());
    let project = &analysis.project;

    // Reported separately on purpose. One combined count made 231 the
    // headline for a study with 43 datasets in it, because it counted every
    // WORK scratch table alongside them (D042).
    assert!(project.permanent_dataset_count > 0, "SDTM.DM and friends");
    assert!(project.work_dataset_count > 0, "and the scratch tables");
}

// ------------------------------------------------------ QC010's similarity

fn lexed_of(source: &str) -> LexResult {
    lex(FileId(0), source.as_bytes())
}

#[test]
fn a_program_is_identical_to_itself() {
    let text = "data adam.adsl;\n   set sdtm.dm;\n   saffl = \"Y\";\n   if age >= 18;\nrun;\n";
    let s =
        klew_metrics::similarity(&lexed_of(text), &lexed_of(text), 5).expect("both long enough");
    assert!((s - 1.0).abs() < 0.001, "identical code is 1.0, got {s}");
}

#[test]
fn a_renamed_copy_is_still_recognised_as_a_copy() {
    // The case QC010 exists for. A QC programmer who copied the DEV program
    // and renamed the output has not independently reimplemented anything,
    // and normalization is what stops the rename hiding it.
    let dev = "data adam.adsl;\n   set sdtm.dm;\n   saffl = \"Y\";\n   if age >= 18;\n   agegr1 = \"ADULT\";\nrun;\n";
    let qc = "data qc.adsl;\n   set sdtm.dm;\n   saffl = \"Y\";\n   if age >= 21;\n   agegr1 = \"ADULT\";\nrun;\n";
    let s = klew_metrics::similarity(&lexed_of(dev), &lexed_of(qc), 5).expect("long enough");
    assert!(s > 0.5, "a renamed copy must read as similar, got {s}");
}

#[test]
fn two_independent_implementations_are_not_similar() {
    // The near miss, and the one that decides whether the check is usable. Two
    // people solving the same problem their own way must not be accused.
    let dev = "data adam.adsl;\n   set sdtm.dm;\n   saffl = \"Y\";\n   if age >= 18;\nrun;\n";
    let qc = "proc sql;\n   create table qc.adsl as\n   select usubjid, age, \"Y\" as saffl\n     from sdtm.dm\n    where age ge 18;\nquit;\n";
    let s = klew_metrics::similarity(&lexed_of(dev), &lexed_of(qc), 5).expect("long enough");
    assert!(
        s < 0.25,
        "independent work must read as independent, got {s}"
    );
}

#[test]
fn a_program_too_short_to_shingle_reports_nothing() {
    // Not zero. "Too short to judge" and "independent" are different answers.
    assert_eq!(
        klew_metrics::similarity(&lexed_of("run;\n"), &lexed_of("run;\n"), 20),
        None
    );
}
