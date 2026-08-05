//! The LOG family end to end.
//!
//! These rules cannot be tested with a `.sas` fixture — they read a directory
//! of logs, not source — so this runs a real audit against `fixtures/logs`
//! and checks both halves: that findings appear with logs, and that nothing
//! appears without them.

use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name)
}

fn audit(logs: Option<PathBuf>) -> klew_model::AuditResult {
    let root = fixture("fixtures/projects/abc001_study");
    let (files, other, _) = klew_cli::discover::discover_all(&root);
    let mut config = klew_cli::config::Config::load_from_project(&root).expect("config");

    // The same resolution the CLI does, so the test sees the layout a real run
    // would: without it the log and output folders are unclassified and no
    // artifact is collected.
    let sas_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    config.layout = klew_cli::layout::resolve(&config.layout, &sas_paths, &other);

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            baseline: Default::default(),
            logs,
            other_paths: other,
        },
    )
}

#[test]
fn logs_produce_findings() {
    let audit = audit(Some(fixture("fixtures/logs/abc001")));

    assert_eq!(audit.logs.len(), 3, "three log files");
    assert!(
        audit.logs.iter().any(|l| l.program.is_some()),
        "logs pair with the programs they belong to by file stem"
    );

    let errors = audit
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "LOG001")
        .expect("LOG001 fires on a log with errors");
    // Critical. The two-tier split inside the log scanner is unchanged — 17
    // patterns mean something is wrong and 4 are worth a look — but where the
    // first tier lands among the other rules is a different question, and the
    // answer is that a wrong number reaching an output outranks everything.
    // An uninitialised variable that finished green is exactly that.
    assert_eq!(errors.severity, klew_model::Severity::Critical);

    // The point of reading logs at all: every line Klew ranks highest in
    // 13_adam_adlb.log is one SAS calls a NOTE. Not one of them is an ERROR:.
    let adlb = audit
        .logs
        .iter()
        .find(|l| l.path.contains("13_adam_adlb"))
        .expect("the messy log");
    // Seven, not nine. Two came back down after a review of what Critical is
    // supposed to mean:
    //
    //   NOTE: Missing values were generated as a result of performing an
    //         operation.
    //   NOTE: Format LBSTRESU was not found or could not be loaded.
    //
    // The first is what `if a > b` does when `a` is missing, which a real run
    // does thousands of times; the second prints the variable unformatted and,
    // under `options nofmterr`, carries on. Neither is evidence that an output
    // is wrong, and both sat on a Critical card next to a step that stopped.
    //
    // Demoted, not dropped — hence four worth a check rather than two.
    assert_eq!(adlb.errors, 7, "{:?}", adlb.entries);
    assert_eq!(
        adlb.notes, 4,
        "length 200, a step with no rows, the missing values and the format"
    );

    // The counts are per pattern, not one total. Eleven problems in a log is
    // a number nobody can act on; two of one kind and one of another is a
    // morning's work with a place to start.
    let card = audit
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "LOG001")
        .expect("LOG001");
    let row = card
        .instances
        .iter()
        .find(|i| i.label.contains("13_adam_adlb"))
        .map(|i| i.label.clone())
        .unwrap_or_else(|| card.title.clone());
    assert!(
        row.contains("2 x a variable was read before it was set"),
        "the repeated pattern carries its count: {row}"
    );

    // The line ODS writes on every run in some setups, excluded by name. One
    // line that always appears is one line a reader learns to scroll past.
    assert!(
        !adlb
            .entries
            .iter()
            .any(|e| e.text.contains("style reference")),
        "the style-reference warning must not be reported"
    );
}

#[test]
fn no_logs_is_not_a_clean_run() {
    // The distinction the whole optional-input design rests on. Without logs
    // the LOG rules must produce nothing at all — never a pass, which would
    // read as "this study's runs were clean".
    let audit = audit(None);

    assert!(audit.logs.is_empty());
    assert!(
        !audit
            .findings
            .iter()
            .any(|f| f.rule.as_str().starts_with("LOG")),
        "no logs means no log findings, in either direction"
    );
}
