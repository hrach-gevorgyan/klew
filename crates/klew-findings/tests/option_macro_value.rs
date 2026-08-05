//! An option set from a macro variable is not a conflicting value.
//!
//! ```sas
//! /* config/02_options.sas */
//! options orientation = landscape;
//!
//! /* macros/m_make_table.sas */
//! %macro make_table(out=, orient=landscape);
//!    options orientation = &orient;
//! %mend;
//! ```
//!
//! Klew reported: `ORIENTATION — LANDSCAPE at 02_options.sas, &ORIENT at
//! m_make_table.sas`. Those are not two values. `&orient` is a parameter whose
//! default is `landscape`, and at every call site it resolves to whatever the
//! caller passed — which cannot be known from the source, so it cannot be
//! known to conflict with anything.
//!
//! Reporting it puts a row on a card that a programmer cannot act on: there is
//! nothing to reconcile, because there is nothing to compare.

mod common;

use common::{context_for, load_files, only};

fn findings(programs: Vec<(&str, &str)>) -> Vec<klew_model::Finding> {
    let project = load_files(
        programs
            .into_iter()
            .map(|(p, s)| (p.to_string(), s.as_bytes().to_vec()))
            .collect(),
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "GPP020")
}

#[test]
fn a_macro_parameter_is_not_a_conflicting_value() {
    let found = findings(vec![
        (
            "config/02_options.sas",
            "options orientation = landscape;\n",
        ),
        (
            "macros/m_make_table.sas",
            "%macro make_table(out=, orient=landscape);\n\
                options orientation = &orient;\n\
                proc report data = &out nowd;\n\
                run;\n\
             %mend make_table;\n",
        ),
    ]);

    assert!(
        found.is_empty(),
        "&orient is a parameter, not a second value: {found:?}"
    );
}

#[test]
fn two_literal_values_still_conflict() {
    // The line the exclusion must not cross. This is the real case: two
    // programs disagreeing about what a missing value prints as, and whichever
    // ran last decides what every table after it shows.
    let found = findings(vec![
        ("config/00_setup.sas", "options missing = '.';\n"),
        (
            "programs/tlf/t_14_3_09_labshift.sas",
            "options missing = ' ';\n\
             proc report data = work.res nowd;\n\
             run;\n",
        ),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_literal_against_a_macro_value_is_not_reported() {
    // Half-known is not known. One side is `landscape` and the other is
    // whatever the caller passed; they may well be the same.
    let found = findings(vec![
        (
            "config/02_options.sas",
            "options orientation = landscape;\n",
        ),
        (
            "programs/tlf/t_14_1_01_disp.sas",
            "options orientation = &page_orient;\n\
             proc report data = work.res nowd;\n\
             run;\n",
        ),
    ]);

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn two_different_macro_values_are_not_reported_either() {
    // Neither is known, so neither can be shown to differ from the other.
    let found = findings(vec![
        ("programs/a.sas", "options orientation = &orient_a;\n"),
        ("programs/b.sas", "options orientation = &orient_b;\n"),
    ]);

    assert!(found.is_empty(), "{found:?}");
}
