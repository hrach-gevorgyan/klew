//! A rule's name has to describe what that rule detects.
//!
//! SAFE020 detects a step that names no dataset and takes `_LAST_`. SAFE021
//! detects a dataset read near the top of a program and written further down.
//! Their `name()` and `looks_for()` strings were the other way round, so every
//! finding either produced arrived under the other's description — and the
//! checklist, which shows the name and the one-liner beside the count, said
//! "Data read before the program that builds it runs · 2 findings" above two
//! findings about `_LAST_`.
//!
//! Nothing catches this by construction: both are High, both are in the same
//! file, and the detectors were correctly paired with their IDs. Only reading
//! the output against the catalogue finds it, which is what this test does.

mod common;

use common::{context_for, load_files};

fn run(files: Vec<(&str, &str)>) -> (Vec<klew_model::Finding>, Vec<klew_model::CheckSummary>) {
    let project = load_files(
        files
            .into_iter()
            .map(|(name, body)| (name.to_string(), body.as_bytes().to_vec()))
            .collect(),
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    klew_findings::evaluate_with_checks(&context)
}

fn named<'a>(checks: &'a [klew_model::CheckSummary], rule: &str) -> &'a klew_model::CheckSummary {
    checks
        .iter()
        .find(|c| c.rule.as_str() == rule)
        .expect("in the registry")
}

#[test]
fn the_last_rule_is_named_for_last() {
    // Two steps naming no dataset: `proc sort;` and `proc print;`.
    let (findings, checks) = run(vec![(
        "programs/01.sas",
        "data work.a;\n   set sdtm.dm;\nrun;\n\nproc sort;\n   by usubjid;\nrun;\n\nproc print;\nrun;\n",
    )]);

    let check = named(&checks, "SAFE020");
    assert!(check.instances > 0, "SAFE020 fires on a bare step");

    let title = findings
        .iter()
        .find(|f| f.rule.as_str() == "SAFE020")
        .map(|f| f.title.clone())
        .unwrap_or_default();
    assert!(
        title.to_lowercase().contains("_last_"),
        "the finding is about _LAST_: {title}"
    );
    assert!(
        !check.name.to_lowercase().contains("builds it")
            && !check.looks_for.to_lowercase().contains("driver"),
        "and its name must not describe the other rule: {} / {}",
        check.name,
        check.looks_for
    );
}

#[test]
fn the_read_before_write_rule_is_named_for_that() {
    // WORK.SUMMARY is read at the top and written at the bottom.
    let (findings, checks) = run(vec![(
        "programs/01.sas",
        "data work.report;\n   set work.summary;\nrun;\n\ndata work.summary;\n   set sdtm.dm;\nrun;\n",
    )]);

    let check = named(&checks, "SAFE021");
    assert!(
        check.instances > 0,
        "SAFE021 fires when a read comes above the write"
    );

    let title = findings
        .iter()
        .find(|f| f.rule.as_str() == "SAFE021")
        .map(|f| f.title.clone())
        .unwrap_or_default();
    assert!(
        !title.to_lowercase().contains("_last_"),
        "the finding is not about _LAST_: {title}"
    );
    assert!(
        check.name.to_lowercase().contains("read"),
        "and its name says so: {}",
        check.name
    );
}
