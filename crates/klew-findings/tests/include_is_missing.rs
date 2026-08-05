//! A file that is not there is not a file somebody else owns.
//!
//! The graph interns any `%include` it cannot match to a program in the study
//! as an `ExternalFile`, which is honest — it is not a file Klew has. TRACE002
//! read that label as a statement about *where* the file lives, and said so:
//!
//! ```text
//! TRACE002 | This study runs code from outside it: "macros/does_not_exist.sas"
//!    ... which lives outside the folder being audited. Whoever owns that file
//!    can change it without touching this study ...
//! ```
//!
//! That path is relative and inside the study. Nobody owns it. It does not
//! exist, the program will not run, and the report described it as a
//! governance question about somebody else's code. `broken_study`'s own header
//! has always drawn the distinction the rule collapsed: "both includes point at
//! files that do not exist. The second one is outside the project boundary
//! entirely."
//!
//! Two findings now. TRACE002 keeps the governance question for paths that
//! genuinely leave the study. TRACE006 reports the one that should have been
//! here and is not.

mod common;

use common::{context_for, load_files, only};

fn findings(source: &str) -> Vec<klew_model::Finding> {
    let project = load_files(
        vec![(
            "programs/10_adam_adsl.sas".to_string(),
            source.as_bytes().to_vec(),
        )],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    klew_findings::evaluate(&context)
}

#[test]
fn a_relative_include_that_resolves_to_nothing_is_missing_not_external() {
    let found = findings(
        "%include \"macros/does_not_exist.sas\";\n\
                          data work.a;\n   set sdtm.dm;\nrun;\n",
    );

    assert_eq!(
        only(&found, "TRACE006").len(),
        1,
        "the file should have been in this study: {found:?}"
    );
    assert!(
        only(&found, "TRACE002").is_empty(),
        "and nobody outside owns it: {:?}",
        only(&found, "TRACE002")
    );
}

#[test]
fn an_absolute_path_is_genuinely_outside_the_study() {
    let found = findings(
        "%include \"/data/shared/global_macros/setup.sas\";\n\
                          data work.a;\n   set sdtm.dm;\nrun;\n",
    );

    assert_eq!(only(&found, "TRACE002").len(), 1, "{found:?}");
    assert!(only(&found, "TRACE006").is_empty(), "{found:?}");
}

#[test]
fn a_unc_path_is_outside_too() {
    let found = findings(
        "%include \"\\\\fileserver\\global\\macros\\archive.sas\";\n\
         data work.a;\n   set sdtm.dm;\nrun;\n",
    );

    assert_eq!(only(&found, "TRACE002").len(), 1, "{found:?}");
    assert!(only(&found, "TRACE006").is_empty(), "{found:?}");
}

#[test]
fn a_drive_letter_is_outside_too() {
    let found = findings(
        "%include \"C:\\studies\\shared\\setup.sas\";\n\
         data work.a;\n   set sdtm.dm;\nrun;\n",
    );

    assert_eq!(only(&found, "TRACE002").len(), 1, "{found:?}");
    assert!(only(&found, "TRACE006").is_empty(), "{found:?}");
}

#[test]
fn a_path_climbing_out_of_the_study_is_outside() {
    let found = findings(
        "%include \"../shared/setup.sas\";\n\
                          data work.a;\n   set sdtm.dm;\nrun;\n",
    );

    assert_eq!(only(&found, "TRACE002").len(), 1, "{found:?}");
    assert!(only(&found, "TRACE006").is_empty(), "{found:?}");
}

#[test]
fn a_path_built_from_a_macro_variable_is_not_called_missing() {
    // Klew cannot know where `&root` points, so it cannot say the file is
    // absent. Claiming a program is unrunnable on the strength of a name it
    // could not resolve is exactly the confident wrongness this rule exists
    // to avoid.
    let found = findings(
        "%include \"&root/macros/setup.sas\";\n\
                          data work.a;\n   set sdtm.dm;\nrun;\n",
    );

    assert!(
        only(&found, "TRACE006").is_empty(),
        "unresolved is not absent: {:?}",
        only(&found, "TRACE006")
    );
}

#[test]
fn an_include_that_resolves_is_reported_by_neither() {
    let project = load_files(
        vec![
            (
                "programs/10_adam_adsl.sas".to_string(),
                b"%include \"macros/m_util.sas\";\ndata work.a;\n   set sdtm.dm;\nrun;\n".to_vec(),
            ),
            (
                "macros/m_util.sas".to_string(),
                b"%macro util();\n   %put NOTE: here;\n%mend util;\n".to_vec(),
            ),
        ],
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    let found = klew_findings::evaluate(&context);

    assert!(only(&found, "TRACE002").is_empty(), "{found:?}");
    assert!(only(&found, "TRACE006").is_empty(), "{found:?}");
}
