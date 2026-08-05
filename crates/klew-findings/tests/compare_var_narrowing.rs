//! A `VAR` statement on `PROC COMPARE` is the strongest narrowing there is.
//!
//! ```sas
//! proc compare base = adam.adlb compare = qc.adlb;
//!    var AVAL BASE CHG;
//! run;
//! ```
//!
//! Thirty variables in ADLB and three of them are checked. AVISITN, ABLFL,
//! PARAMCD, the toxicity grades, the treatment variables — none of them is
//! compared, and the comparison passes without ever having looked. That is a
//! wider hole than `criterion=`, which at least compares every variable and
//! only forgives small differences.
//!
//! Klew reported `criterion`, `method` and `no listall` on exactly this step
//! and said nothing about the `var`. A QC lead reading that is told the
//! comparison is narrowed on three counts when it is narrowed on four, and
//! the fourth is the one that matters.
//!
//! `VAR` with no `WITH` is the case. `PROC COMPARE` also takes
//! `var x; with y;` to compare differently-named variables, which is a
//! deliberate mapping rather than an exclusion — but it is still only the
//! named variables, so it narrows too.

mod common;

use common::{context_for, load_files, only};

fn compare_step(body: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![(
            "qc/qc_adlb.sas".to_string(),
            format!(
                "data adam.adlb;\n   set sdtm.lb;\nrun;\n\
                 data qc.adlb;\n   set sdtm.lb;\nrun;\n\n{body}"
            )
            .into_bytes(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    only(&klew_findings::evaluate(&context), "QC020")
}

#[test]
fn a_var_statement_narrows_the_comparison() {
    let found = compare_step(
        "proc compare base = adam.adlb compare = qc.adlb listall;\n\
            var AVAL BASE CHG;\n\
         run;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].detail.to_lowercase().contains("var")
            || found[0]
                .instances
                .iter()
                .any(|i| i.label.to_lowercase().contains("var")),
        "the finding says which narrowing it found: {} / {:?}",
        found[0].detail,
        found[0].instances
    );
}

#[test]
fn a_comparison_of_everything_is_still_fair() {
    // The near-miss. No VAR statement means every variable is compared, which
    // is what a QC comparison is supposed to do.
    let found = compare_step(
        "proc compare base = adam.adlb compare = qc.adlb listall;\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn var_with_with_is_a_mapping_and_still_narrows() {
    // `var A; with B;` compares A against B — a deliberate mapping for
    // differently-named variables. It is not an exclusion in spirit, but it
    // is still only the named variables, so the rest went unchecked.
    let found = compare_step(
        "proc compare base = adam.adlb compare = qc.adlb listall;\n\
            var AVAL;\n\
            with QCVAL;\n\
         run;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_variable_called_var_in_an_id_list_is_not_a_var_statement() {
    // `var` only counts at the start of a statement. Some studies really do
    // have a variable called VAR — it is the column name PROC TRANSPOSE
    // produces — and one appearing in an ID list is not a VAR statement.
    let found = compare_step(
        "proc compare base = adam.adlb compare = qc.adlb listall;\n\
            id USUBJID VAR;\n\
         run;\n",
    );

    // The ID is a narrowing in its own right, so this does report — but for
    // the id, never for a phantom var.
    assert_eq!(found.len(), 1, "{found:?}");
    let text = format!("{} {:?}", found[0].detail, found[0].instances);
    assert!(
        !text.to_lowercase().contains("var "),
        "no VAR statement here: {text}"
    );
}
