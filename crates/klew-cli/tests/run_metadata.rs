//! What the report says about the run that produced it.
//!
//! A report that cannot say when it was produced, or how long it took, is a
//! report nobody can file. These are the fields that answer that, and the
//! property that matters most about them is that they stay *out* of the
//! analysis: `audit::run` must return the same bytes twice, so the timings are
//! measured by the caller and stamped afterwards.

use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name)
}

fn audit(now: i64) -> klew_model::AuditResult {
    let root = fixture("fixtures/projects/simple_study");
    let (files, other, _) = klew_cli::discover::discover_all(&root);
    let config = klew_cli::config::Config::load_from_project(&root).expect("config");

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now,
            baseline: Default::default(),
            logs: None,
            other_paths: other,
        },
    )
}

#[test]
fn the_analysis_does_not_read_the_clock() {
    // The whole point of stamping the duration outside `run`. If the analysis
    // measured its own wall clock, every snapshot test in the workspace would
    // hold a number that changes on every machine and every run, and the
    // suite would either be flaky or would have to stop comparing whole
    // reports — which is the comparison that catches the most.
    let first = audit(0);
    let second = audit(0);

    assert_eq!(first.duration_ms, 0, "left for the caller to fill in");
    assert_eq!(first.platform, "", "left for the caller to fill in");
    assert_eq!(
        serde_json::to_string(&first).expect("serialise"),
        serde_json::to_string(&second).expect("serialise"),
        "two runs over the same code produce identical reports"
    );
}

#[test]
fn the_clock_is_the_callers_to_set() {
    // `--now` exists so a run can be reproduced. Whatever it is given is what
    // the report says, including a pinned zero.
    assert_eq!(audit(0).generated_at, 0);
    assert_eq!(audit(1_767_225_600).generated_at, 1_767_225_600);
    assert_eq!(audit(1_767_225_600).project.scanned_at, 1_767_225_600);
}

#[test]
fn timings_survive_a_round_trip() {
    // Both fields are `serde(default)`, so a 0.4.0 report still parses. That
    // is the reason they are additive rather than a new required block.
    let mut audit = audit(1_767_225_600);
    audit.duration_ms = 1_842;
    audit.platform = "linux x86_64".to_string();

    let json = serde_json::to_string(&audit).expect("serialise");
    let back: klew_model::AuditResult = serde_json::from_str(&json).expect("parse");

    assert_eq!(back.duration_ms, 1_842);
    assert_eq!(back.platform, "linux x86_64");

    let older = json
        .replace(",\"duration_ms\":1842", "")
        .replace(",\"platform\":\"linux x86_64\"", "");
    let back: klew_model::AuditResult = serde_json::from_str(&older).expect("parse without them");
    assert_eq!(back.duration_ms, 0);
    assert_eq!(back.platform, "");
}
