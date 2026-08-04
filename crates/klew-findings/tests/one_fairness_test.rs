//! One definition of a fair comparison, used by everything that reports on it.
//!
//! The report said "5 unfair comparisons" on one screen and "1 finding" on
//! another, about the same five PROC COMPAREs. Both were reading the same
//! data and applying their own rule to it: the card counted `id` and
//! `keep=`/`drop=` as narrowing, QC020 did not. Neither number was wrong for
//! its own definition, which is the problem — a reader has no way to know
//! there were two.
//!
//! The definition lives on the `Comparison` now. QC020 fires on it and the
//! card renders it, so the two cannot disagree without the test failing.

mod common;

use common::{context_for, load_files, only};

fn project(source: &str) -> common::Project {
    load_files(
        vec![("qc/30_qc_adsl.sas".to_string(), source.as_bytes().to_vec())],
        None,
        0,
    )
}

fn fairness(source: &str) -> (Vec<String>, usize) {
    let project = project(source);
    let context = context_for(&project, Default::default(), Vec::new());

    let comparisons = klew_findings::comparisons(&context);
    let reasons = comparisons
        .first()
        .map(|c| c.unfair_because.clone())
        .unwrap_or_default();

    let findings = only(&klew_findings::evaluate(&context), "QC020");
    (reasons, findings.len())
}

#[test]
fn an_id_statement_makes_a_comparison_unfair() {
    // The case the two disagreed about. Four of abc001's five comparisons are
    // exactly this: listall, exact values, and an `id` that pairs rows by key
    // so a different order — or a row missing from one side — passes.
    let (reasons, found) = fairness(
        "proc compare base=work.prod_adsl compare=qc.adsl listall;\n\
         id USUBJID;\n\
         run;\n",
    );

    assert_eq!(reasons, vec!["id"]);
    assert_eq!(
        found, 1,
        "QC020 fires on the same comparison the card marks"
    );
}

#[test]
fn keep_and_drop_make_a_comparison_unfair() {
    let (reasons, found) =
        fairness("proc compare base=work.prod_adsl(drop=_dsn) compare=qc.adsl listall;\nrun;\n");

    assert_eq!(reasons, vec!["keep/drop"]);
    assert_eq!(found, 1);
}

#[test]
fn a_full_comparison_is_fair_and_reports_nothing() {
    // The near-miss, and the one that matters: everything compared, exact
    // match, and every difference printed. Nothing to say.
    let (reasons, found) =
        fairness("proc compare base=work.prod_adsl compare=qc.adsl listall;\nrun;\n");

    assert!(reasons.is_empty(), "nothing narrows this: {reasons:?}");
    assert_eq!(found, 0, "and QC020 stays quiet");
}

#[test]
fn every_reason_is_named_once_and_only_once() {
    let (reasons, found) = fairness(
        "proc compare base=work.prod_adeg(keep=usubjid aval) compare=qc.adeg criterion=1e-8;\n\
         id USUBJID PARAMCD;\n\
         run;\n",
    );

    assert_eq!(
        reasons,
        vec!["criterion", "id", "keep/drop", "no listall"],
        "in a fixed order, strictest first"
    );
    assert_eq!(found, 1, "one finding carrying all four reasons");
}
