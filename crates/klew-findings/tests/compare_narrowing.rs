//! What a `PROC COMPARE` actually compared.
//!
//! "Checked" and "checked exactly" are different claims, and three things sit
//! between them. `criterion=` loosens what counts as equal. `id` changes what
//! is matched against what — observations pair by key rather than by position,
//! so two datasets in different order can pass, and rows present in only one
//! of them can go unremarked. `keep=` and `drop=` remove variables from the
//! comparison altogether, and a variable that was never compared is a variable
//! nobody validated.
//!
//! None of the three is wrong. Each is routine and often correct. But a
//! coverage table that says "checked" without saying which of them were in
//! play is telling a reader something that is true and useless.

mod common;

use common::{context_for, load_files};

fn comparisons(source: &str) -> Vec<klew_model::Comparison> {
    let project = load_files(
        vec![("qc/30_qc_adsl.sas".to_string(), source.as_bytes().to_vec())],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    klew_findings::comparisons(&context)
}

#[test]
fn a_plain_compare_narrows_nothing() {
    // The near-miss, and the one that matters most. `listall` and `allobs`
    // change what is *printed* and never what counts as equal, so a comparison
    // carrying them is still exact and must not be flagged — flag it and a
    // reader learns the flag means nothing.
    let found =
        comparisons("proc compare base=work.prod_adsl compare=qc.adsl listall allobs;\nrun;\n");

    assert_eq!(found.len(), 1);
    assert!(found[0].exact, "nothing here loosens the match");
    assert!(found[0].id_variables.is_empty());
    assert!(found[0].narrowed.is_empty());
    assert_eq!(found[0].options, vec!["listall", "allobs"]);
}

#[test]
fn an_id_statement_is_recorded() {
    // Matching by key rather than by position. Written as a statement, not an
    // option, which is why it was invisible: the option scan never saw it.
    let found = comparisons(
        "proc compare base=work.prod_adsl compare=qc.adsl listall;\n\
         id USUBJID PARAMCD VISITNUM;\n\
         run;\n",
    );

    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].id_variables,
        vec!["USUBJID", "PARAMCD", "VISITNUM"]
    );
    assert!(
        found[0].exact,
        "an id statement changes what is matched, not what counts as equal"
    );
}

#[test]
fn keep_and_drop_are_recorded_from_either_side() {
    // Dataset options, so they attach to `base=` or `compare=` rather than to
    // the step. Either side narrows the comparison equally.
    let found = comparisons(
        "proc compare base=work.prod_adsl(drop=_dsn _seq) compare=qc.adsl(keep=usubjid trt01p);\n\
         run;\n",
    );

    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].narrowed,
        vec!["base drop=_dsn _seq", "compare keep=usubjid trt01p"]
    );
    // The dataset names survive the options in parentheses.
    assert_eq!(found[0].base, "WORK.PROD_ADSL");
    assert_eq!(found[0].compare, "QC.ADSL");
}

#[test]
fn a_criterion_is_still_the_one_that_makes_it_inexact() {
    // `exact` keeps its meaning: it is about what counts as equal. id and
    // keep/drop are reported alongside it rather than folded into it, because
    // a reader deciding whether to trust a check needs to know which of the
    // three is in play, not that "something" was.
    let found = comparisons(
        "proc compare base=work.prod_adeg compare=qc.adeg criterion=1e-8 listall;\n\
         id USUBJID PARAMCD;\n\
         run;\n",
    );

    assert_eq!(found.len(), 1);
    assert!(!found[0].exact);
    assert_eq!(found[0].id_variables, vec!["USUBJID", "PARAMCD"]);
    assert!(found[0].options.iter().any(|o| o == "criterion=1e-8"));
}
