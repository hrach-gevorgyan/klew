//! GPP020 reports options that differ *between programs*.
//!
//! It bucketed every `options` setting in the study by name and reported any
//! name with more than one value, without looking at which file each came
//! from. So a program that sets an option, runs a step, and sets it back — the
//! practice GPP020's own remedy recommends, word for word — was reported as a
//! conflict.
//!
//! The rule is named for a disagreement between programs because that is the
//! one that matters: `OPTIONS` is global and sticky, so two *files* disagreeing
//! means the behaviour depends on run order and neither file says so. Two
//! values inside one file is a program managing its own scope, and the scope
//! is visible to anyone reading it.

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
fn two_programs_disagreeing_is_reported() {
    let found = findings(vec![
        ("programs/10_setup.sas", "options missing = ' ';\n"),
        ("programs/20_tables.sas", "options missing = '.';\n"),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].title.contains("MISSING"),
        "and it names the option: {}",
        found[0].title
    );
}

#[test]
fn setting_it_back_in_the_same_file_is_not_a_conflict() {
    // The near-miss that matters, because it is what the remedy prescribes:
    // "set it back afterwards in the same file so the change cannot escape."
    let found = findings(vec![(
        "programs/10_setup.sas",
        "options missing = ' ';\n\
         \n\
         data work.report;\n\
            set adam.adsl;\n\
         run;\n\
         \n\
         options missing = '.';\n",
    )]);

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_program_that_restores_still_reports_a_real_disagreement() {
    // And the scope exemption must not swallow the finding. This study has a
    // genuine conflict between two files; that one of them also restores its
    // own change does not make the conflict go away.
    let found = findings(vec![
        (
            "programs/10_setup.sas",
            "options missing = ' ';\n\
             data work.a; set b; run;\n\
             options missing = '.';\n",
        ),
        ("programs/20_tables.sas", "options missing = 'X';\n"),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn one_value_everywhere_is_not_a_conflict() {
    let found = findings(vec![
        ("programs/10_setup.sas", "options missing = ' ';\n"),
        ("programs/20_tables.sas", "options missing = ' ';\n"),
    ]);

    assert!(found.is_empty(), "{found:?}");
}
