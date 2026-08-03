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
    let (files, _) = klew_cli::discover::discover(&root);
    let config = klew_cli::config::Config::load_from_project(&root).expect("config");

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            baseline: Default::default(),
            logs,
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
    assert_eq!(errors.severity, klew_model::Severity::Critical);

    // The point of reading logs at all: three of the four things Klew calls
    // errors in 13_adam_adlb.log are lines SAS calls notes.
    let adlb = audit
        .logs
        .iter()
        .find(|l| l.path.contains("13_adam_adlb"))
        .expect("the messy log");
    assert_eq!(adlb.errors, 3, "merge repeats, uninitialized, conversion");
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
