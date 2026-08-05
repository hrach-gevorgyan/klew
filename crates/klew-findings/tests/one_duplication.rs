//! One rule counts duplicated code, once.
//!
//! DUP001 found exact copies; DUP002 found the copy-then-rename, folding
//! identifiers so it matched a longer, looser block. DUP002 tried to avoid
//! reporting DUP001's work again by excluding groups whose occurrences began
//! on the same line — and folding identifiers makes the block start a line or
//! two earlier, so the test never matched. On abc001:
//!
//! ```text
//! DUP001   file 24 lines  75–93     file 25 lines 342–353
//! DUP002   file 24 lines  53–93     file 25 lines 341–362
//! ```
//!
//! DUP002's spans contain DUP001's. The same duplicated code, one card each,
//! Medium each. A reader added five blocks and three blocks and got eight.
//!
//! The same shape as QC020 counting five unfair comparisons while the card
//! counted one: a single question with two implementations, both defensible,
//! neither reconcilable by anyone reading the report.
//!
//! Now one rule. It runs both passes, reports an exact match as exact, and
//! reports a renamed match only where it does not overlap one already counted.

mod common;

use common::{context_for, load_files, only};

/// Long enough to clear both minimum-token thresholds.
fn block(prefix: &str) -> String {
    format!(
        "data work.{p}_out;\n\
            set work.{p}_in;\n\
            if {p}_flag = 1 and not missing({p}_value) then do;\n\
               {p}_grade = 1;\n\
               {p}_label = \"Grade 1\";\n\
            end;\n\
            else if {p}_flag = 2 then do;\n\
               {p}_grade = 2;\n\
               {p}_label = \"Grade 2\";\n\
            end;\n\
            else if {p}_flag = 3 then do;\n\
               {p}_grade = 3;\n\
               {p}_label = \"Grade 3\";\n\
            end;\n\
            else if {p}_flag = 4 then do;\n\
               {p}_grade = 4;\n\
               {p}_label = \"Grade 4\";\n\
            end;\n\
            else if {p}_flag = 5 then do;\n\
               {p}_grade = 5;\n\
               {p}_label = \"Grade 5\";\n\
            end;\n\
            else do;\n\
               {p}_grade = 0;\n\
               {p}_label = \"None\";\n\
            end;\n\
            if {p}_grade >= 3 then {p}_severe = 1;\n\
            else {p}_severe = 0;\n\
            keep usubjid {p}_grade {p}_label {p}_severe;\n\
         run;\n",
        p = prefix
    )
}

fn findings(programs: Vec<(&str, String)>) -> Vec<klew_model::Finding> {
    let project = load_files(
        programs
            .into_iter()
            .map(|(p, s)| (p.to_string(), s.into_bytes()))
            .collect(),
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "DUP001")
}

#[test]
fn an_exact_copy_is_reported_once() {
    let found = findings(vec![
        ("programs/10_a.sas", block("lb")),
        ("programs/20_b.sas", block("lb")),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_renamed_copy_is_reported_once() {
    let found = findings(vec![
        ("programs/10_a.sas", block("lb")),
        ("programs/20_b.sas", block("vs")),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn one_block_is_never_counted_by_two_passes() {
    // The regression this file exists for. An exact copy is also a renamed
    // copy — identifiers that match trivially survive folding — so both passes
    // find it, and the renamed pass finds a longer span around it. It is one
    // piece of duplicated code and belongs on one row.
    let found = findings(vec![
        ("programs/10_a.sas", block("lb")),
        ("programs/20_b.sas", block("lb")),
        ("programs/30_c.sas", block("vs")),
    ]);

    assert_eq!(
        found.len(),
        1,
        "three copies of one block, exact and renamed, is one finding: {found:?}"
    );
}

#[test]
fn dup002_no_longer_exists() {
    let project = load_files(
        vec![
            ("programs/10_a.sas".to_string(), block("lb").into_bytes()),
            ("programs/20_b.sas".to_string(), block("vs").into_bytes()),
        ],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    let all = klew_findings::evaluate(&context);

    assert!(
        only(&all, "DUP002").is_empty(),
        "the renamed case is DUP001's now"
    );
}

#[test]
fn ordinary_short_steps_are_not_duplication() {
    // Every study is full of `data x; set y; run;`. Folding identifiers makes
    // them all match each other, which is why the renamed pass needs a much
    // longer minimum than the exact one.
    let found = findings(vec![
        (
            "programs/10_a.sas",
            "data work.one;\n   set sdtm.dm;\nrun;\n".to_string(),
        ),
        (
            "programs/20_b.sas",
            "data work.two;\n   set sdtm.ae;\nrun;\n".to_string(),
        ),
    ]);

    assert!(found.is_empty(), "{found:?}");
}
