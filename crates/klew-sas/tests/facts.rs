//! The Phase 3 gate, measured rather than asserted loosely:
//!
//!   1. ≥95% correct input/output dataset identification across the corpus.
//!   2. **Zero silent omissions** — if Klew's answer differs from the
//!      hand-written expectation, the file must carry a diagnostic saying so.
//!
//! The second is the one that matters. Accuracy below 100% is a known
//! limitation; a wrong answer with nothing to flag it is a lineage graph that
//! looks authoritative and is not.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::parse_file;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Expectations {
    files: BTreeMap<String, FileExpectation>,
}

#[derive(Debug, Deserialize)]
struct FileExpectation {
    #[serde(default)]
    reads: Vec<String>,
    #[serde(default)]
    writes: Vec<String>,
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser")
}

fn load() -> Expectations {
    let path = fixtures_dir().join("expected.toml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    toml::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

struct Outcome {
    name: String,
    expected: BTreeSet<String>,
    actual: BTreeSet<String>,
    diagnostics: usize,
}

impl Outcome {
    fn missing(&self) -> Vec<&String> {
        self.expected.difference(&self.actual).collect()
    }
    fn invented(&self) -> Vec<&String> {
        self.actual.difference(&self.expected).collect()
    }
    fn correct(&self) -> usize {
        self.expected.intersection(&self.actual).count()
    }
}

/// Reads and writes as `R:NAME` / `W:NAME`, so a dataset read where it should
/// have been written counts as both a miss and an invention rather than
/// silently passing.
fn run_corpus() -> Vec<Outcome> {
    let expectations = load();
    let mut outcomes = Vec::new();

    for (name, expected) in &expectations.files {
        let path = fixtures_dir().join(name);
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let lexed = lex(FileId(0), &bytes);
        let parsed = parse_file(FileId(0), &lexed);

        let mut actual = BTreeSet::new();
        for r in parsed.reads() {
            actual.insert(format!("R:{}", r.name));
        }
        for w in parsed.writes() {
            actual.insert(format!("W:{}", w.name));
        }

        let mut expected_set = BTreeSet::new();
        for r in &expected.reads {
            expected_set.insert(format!("R:{r}"));
        }
        for w in &expected.writes {
            expected_set.insert(format!("W:{w}"));
        }

        outcomes.push(Outcome {
            name: name.clone(),
            expected: expected_set,
            actual,
            diagnostics: parsed.diagnostics.len(),
        });
    }

    outcomes
}

#[test]
fn dataset_identification_is_at_least_95_percent_correct() {
    let outcomes = run_corpus();

    let total_expected: usize = outcomes.iter().map(|o| o.expected.len()).sum();
    let total_correct: usize = outcomes.iter().map(|o| o.correct()).sum();
    let total_invented: usize = outcomes.iter().map(|o| o.invented().len()).sum();

    let recall = total_correct as f64 / total_expected as f64 * 100.0;
    let precision = total_correct as f64 / (total_correct + total_invented).max(1) as f64 * 100.0;

    let mut report = format!(
        "\n{total_correct}/{total_expected} references correct ({recall:.1}% recall), \
         {total_invented} invented ({precision:.1}% precision)\n"
    );
    for outcome in &outcomes {
        let missing = outcome.missing();
        let invented = outcome.invented();
        if missing.is_empty() && invented.is_empty() {
            continue;
        }
        report.push_str(&format!(
            "  {}\n    missing:  {:?}\n    invented: {:?}\n",
            outcome.name, missing, invented
        ));
    }

    // Printed on success too: the gate is a number, and a number nobody looks
    // at drifts. `cargo test -p klew-sas -- --nocapture` shows it.
    println!("{}", report.trim_end());

    assert!(
        recall >= 95.0 && precision >= 95.0,
        "below the Phase 3 gate:{report}"
    );
}

#[test]
fn nothing_is_ever_missed_silently() {
    // The criterion that matters. Klew may fail to interpret a construct; it
    // may not do so without saying anything.
    let outcomes = run_corpus();
    let mut silent = Vec::new();

    for outcome in &outcomes {
        let wrong = !outcome.missing().is_empty() || !outcome.invented().is_empty();
        if wrong && outcome.diagnostics == 0 {
            silent.push(format!(
                "  {}\n    missing:  {:?}\n    invented: {:?}",
                outcome.name,
                outcome.missing(),
                outcome.invented()
            ));
        }
    }

    assert!(
        silent.is_empty(),
        "these files disagree with the expectations and emitted NO diagnostic, \
         which is the failure mode the whole project exists to avoid:\n{}",
        silent.join("\n")
    );
}

#[test]
fn null_step_writes_nothing() {
    let parsed = parse_fixture("null_step.sas");
    let writes: Vec<&str> = parsed.writes().map(|d| d.name.as_str()).collect();
    assert!(
        writes.is_empty(),
        "_NULL_ must never become a dataset, got {writes:?}"
    );
    assert_eq!(
        parsed.reads().map(|d| d.name.as_str()).collect::<Vec<_>>(),
        vec!["ADAM.ADSL"]
    );
}

#[test]
fn dataset_options_are_stripped_from_names() {
    let parsed = parse_fixture("dataset_options.sas");
    for reference in parsed.reads().chain(parsed.writes()) {
        assert!(
            !reference.name.contains('(') && !reference.name.contains('='),
            "option text leaked into the name: {}",
            reference.name
        );
    }
}

#[test]
fn bare_names_normalize_into_work() {
    let parsed = parse_fixture("implicit_last_dataset.sas");
    for reference in parsed.reads().chain(parsed.writes()) {
        assert!(
            reference.name.contains('.'),
            "{} was not normalized to LIB.NAME",
            reference.name
        );
    }
}

#[test]
fn proc_compare_reads_both_of_its_inputs() {
    // base= and compare=. A parser that only knows data= loses the entire QC
    // lineage and reports nothing missing.
    let parsed = parse_fixture("known_procs.sas");
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();
    assert!(reads.contains("ADAM.ADSL"), "base= lost: {reads:?}");
    assert!(reads.contains("QC.ADSL"), "compare= lost: {reads:?}");
}

#[test]
fn proc_append_inverts_base_and_data() {
    let parsed = parse_fixture("proc_append_and_view.sas");
    let writes: BTreeSet<&str> = parsed.writes().map(|d| d.name.as_str()).collect();
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();

    assert!(
        writes.contains("ADAM.ADAE_ALL"),
        "base= is the write: {writes:?}"
    );
    assert!(reads.contains("ADAM.ADAE"), "data= is the read: {reads:?}");
}

#[test]
fn sql_subqueries_are_not_a_lineage_hole() {
    // The classic PROC SQL omission: tables inside where- and from-subqueries.
    let parsed = parse_fixture("proc_sql_subquery.sas");
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();

    for expected in ["ADAM.ADAE", "ADAM.ADSL", "WORK.AE_OF_INTEREST", "SDTM.DM"] {
        assert!(
            reads.contains(expected),
            "{expected} missing from {reads:?}"
        );
    }
}

#[test]
fn sql_update_and_delete_read_as_well_as_write() {
    // Recording only the write produces a false "written but never read".
    let parsed = parse_fixture("proc_sql_insert.sas");
    let reads: BTreeSet<&str> = parsed.reads().map(|d| d.name.as_str()).collect();
    let writes: BTreeSet<&str> = parsed.writes().map(|d| d.name.as_str()).collect();

    assert!(reads.contains("WORK.AE_SUMMARY"), "{reads:?}");
    assert!(writes.contains("WORK.AE_SUMMARY"), "{writes:?}");
}

#[test]
fn passthrough_tables_do_not_become_sas_datasets() {
    let parsed = parse_fixture("sql_passthrough.sas");
    let all: Vec<&str> = parsed
        .reads()
        .chain(parsed.writes())
        .map(|d| d.name.as_str())
        .collect();

    assert!(
        !all.iter().any(|n| n.contains("CLINICAL")),
        "Oracle tables must not become Dataset entities: {all:?}"
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|d| d.message.contains("pass-through")),
        "and the external source must be reported"
    );
}

#[test]
fn generated_code_is_reported_rather_than_guessed() {
    let parsed = parse_fixture("call_execute.sas");

    let all: Vec<&str> = parsed
        .reads()
        .chain(parsed.writes())
        .map(|d| d.name.as_str())
        .collect();
    assert!(
        !all.iter().any(|n| n.starts_with("SDTM.")),
        "the SDTM names are fragments of a generated string, not references: {all:?}"
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .filter(|d| d.message.contains("generated at run time"))
            .count()
            >= 3,
        "each generator must be reported"
    );
}

#[test]
fn a_step_naming_no_input_says_so() {
    let parsed = parse_fixture("implicit_last_dataset.sas");
    let count = parsed
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("_LAST_"))
        .count();
    assert!(
        count >= 3,
        "three steps name no input; got {count} diagnostics"
    );
}

#[test]
fn every_fact_carries_a_span_inside_the_file() {
    for name in load().files.keys() {
        let parsed = parse_fixture(name);
        let bytes = fs::read(fixtures_dir().join(name)).expect("read");
        let lines = String::from_utf8_lossy(&bytes).lines().count() as u32;

        for fact in &parsed.facts {
            let span = fact.span();
            assert!(
                span.line_start >= 1 && span.line_end <= lines,
                "{name}: fact at {}-{} outside a {lines}-line file: {fact:?}",
                span.line_start,
                span.line_end
            );
        }
    }
}

fn parse_fixture(name: &str) -> klew_sas::ParsedFile {
    let bytes = fs::read(fixtures_dir().join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"));
    let lexed = lex(FileId(0), &bytes);
    parse_file(FileId(0), &lexed)
}
