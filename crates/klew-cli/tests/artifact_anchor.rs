//! A finding about a file on disk must point at the program that makes it.
//!
//! `output/t_14_3_5_lbshift.lst` is empty. The report said so and pointed at
//! `config/study_formats.sas:7`, then printed seven lines of `proc format`
//! underneath it — because the rule anchors to the first program in the study
//! when it cannot work out whose file it is, and the report draws a snippet at
//! whatever span a finding carries.
//!
//! Every finding carries a span by contract (`CONSTRAINTS.md` C5), so the
//! answer is not "no span": it is to find the right one. A listing named after
//! an output this study produces belongs to the program that produces it, and
//! the graph has known that all along.

use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name)
}

fn audit() -> klew_model::AuditResult {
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
            include_snippets: true,
            now: 0,
            baseline: Default::default(),
            logs: Some(fixture("fixtures/projects/abc001_study/logs")),
            other_paths: other,
        },
    )
}

/// The path each finding points at, for one rule.
fn anchors(audit: &klew_model::AuditResult, rule: &str) -> Vec<String> {
    audit
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == rule)
        .flat_map(|f| f.locations.iter())
        .map(|span| audit.files[span.file.0 as usize].path.clone())
        .collect()
}

#[test]
fn an_empty_listing_points_at_the_program_that_writes_it() {
    let audit = audit();
    let pointed = anchors(&audit, "RUN004");

    assert!(!pointed.is_empty(), "RUN004 fires on abc001");
    assert!(
        !pointed.iter().any(|p| p.contains("study_formats")),
        "a file-on-disk finding must not land on the study's first program: {pointed:?}"
    );
    assert!(
        pointed.iter().all(|p| p.contains("22_tlf_lb_shift")),
        "t_14_3_5_lbshift.lst belongs to the program that writes that output: {pointed:?}"
    );
}

#[test]
fn a_file_finding_carries_no_snippet() {
    // The snippet is what made this actively misleading rather than merely
    // useless: seven lines of `proc format` printed under "this listing is
    // empty" reads as the cause. A file on disk has no line of code behind it
    // and the report should not invent one, even now that the span is right —
    // the program that writes the output is a place to go, not evidence for
    // the claim.
    let audit = audit();

    for rule in ["RUN004", "RUN006", "RUN007"] {
        for finding in audit.findings.iter().filter(|f| f.rule.as_str() == rule) {
            assert!(
                finding.snippet.is_none(),
                "{rule} is about a file on disk and must carry no source snippet"
            );
        }
    }
}
