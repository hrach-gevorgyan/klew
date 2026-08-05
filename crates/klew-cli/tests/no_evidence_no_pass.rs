//! No evidence is not a pass.
//!
//! Six rules read files the run left behind rather than the code. Each guarded
//! itself with "if there are none of these, return nothing" — correct as a
//! guard, and the report printed the result as `pass`.
//!
//! So Klew, given a study and no logs, reported that its logs were clean. The
//! Run logs card said "Klew was given no logs for this study, so nothing here
//! is known about what happened" on the same run, in the same report. One of
//! those two sentences was a lie and it was the one on the checklist, which is
//! the screen somebody signs.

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

fn check<'a>(audit: &'a klew_model::AuditResult, rule: &str) -> &'a klew_model::CheckSummary {
    audit
        .checks
        .iter()
        .find(|c| c.rule.as_str() == rule)
        .expect("rule is in the registry")
}

#[test]
fn without_logs_the_log_checks_say_they_could_not_look() {
    let audit = audit(None);

    for rule in ["LOG001", "LOG003"] {
        let check = check(&audit, rule);
        assert!(
            !check.ran,
            "{rule} reported a pass on logs it was never given"
        );
        assert!(
            check
                .skipped_because
                .as_deref()
                .is_some_and(|why| why.contains("log")),
            "{rule} says why: {:?}",
            check.skipped_because
        );
    }
}

#[test]
fn with_logs_the_log_checks_run_and_find_what_they_always_found() {
    // The near-miss. A skip that swallowed the real findings would be a worse
    // bug than the one it fixes.
    let audit = audit(Some(fixture("fixtures/projects/abc001_study/logs")));

    let log001 = check(&audit, "LOG001");
    assert!(log001.ran);
    // Eight, not nine. One log's only graded line was a format that would not
    // load, which is now a note worth a check rather than evidence an output
    // is wrong — so that log leaves this card and joins the other one. The
    // point of the test is that the checks still *run* and still find things;
    // the split between the two bands is a separate decision.
    assert_eq!(log001.instances, 8, "the logs that need fixing");

    let log003 = check(&audit, "LOG003");
    assert!(log003.ran);
    assert_eq!(log003.instances, 4, "and the ones worth a check");
}

#[test]
fn the_artifact_checks_run_when_there_are_artifacts() {
    // abc001 has an output folder and a logs folder on disk, so all four of
    // these have something to look at and must not report a skip.
    let audit = audit(None);

    for rule in ["RUN001", "RUN002", "RUN006", "RUN007"] {
        let check = check(&audit, rule);
        assert!(
            check.ran,
            "{rule} has artifacts to read and must not skip: {:?}",
            check.skipped_because
        );
    }
}

#[test]
fn a_study_with_no_output_folder_is_not_a_study_with_no_missing_outputs() {
    // The case that started this: an empty output folder means every
    // deliverable is missing, and the rule that reports missing deliverables
    // returned nothing because there was nothing in the folder to compare
    // against.
    let root = fixture("fixtures/projects/clean_study");
    let (files, other, _) = klew_cli::discover::discover_all(&root);
    let config = klew_cli::config::Config::load_from_project(&root).expect("config");

    let audit = klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            baseline: Default::default(),
            logs: None,
            other_paths: other,
        },
    );

    for rule in ["RUN001", "RUN006"] {
        let check = check(&audit, rule);
        assert!(
            !check.ran,
            "{rule} has no files to read in clean_study and must say so"
        );
    }
}
