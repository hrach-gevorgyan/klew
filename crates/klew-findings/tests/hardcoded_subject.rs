//! A subject identifier written into the code.
//!
//! Somebody finds one subject wrong the week before a data cut, patches it in
//! the derivation, and the patch ships. The next cut has that subject's value
//! forced whatever the raw data now says, and nothing in the output shows it:
//! the table is one row different from the database and no log line mentions
//! it. It is the defect a reviewer is most likely to miss and least likely to
//! forgive.
//!
//! Deliberately narrow. HARD002 was a hardcoded-*threshold* rule and was
//! removed for its false-positive rate (D036) — "any literal in derivation
//! logic" cannot be made quiet. A subject identifier is different: there is no
//! legitimate reason for one to appear in a study's code at all.
//!
//! The near-misses are what keep it that way. Comparing a subject variable to
//! a macro variable is how a parameterised program is written; building
//! `usubjid` from its parts is how every SDTM program starts; and a test for
//! missing is not a subject at all.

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
    only(&klew_findings::evaluate(&context), "HARD003")
}

#[test]
fn a_subject_id_in_an_if_is_reported() {
    let found = findings(
        "data adam.adsl;\n\
            set sdtm.dm;\n\
            if usubjid = \"ABC-001-045\" then aval = .;\n\
         run;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
    // The subject has to be findable in what a reader sees. A single
    // occurrence carries it in the title; several are aggregated into
    // instances, and both count.
    let shown = format!(
        "{} {}",
        found[0].title,
        found[0]
            .instances
            .iter()
            .map(|i| i.label.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    assert!(
        shown.contains("ABC-001-045"),
        "the subject is named so it can be looked up: {shown}"
    );
}

#[test]
fn a_subject_id_in_a_where_is_reported() {
    let found = findings(
        "proc print data=adam.adsl;\n\
            where subjid ne '045';\n\
         run;\n",
    );

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_list_of_subjects_is_reported_once_per_subject() {
    let found = findings(
        "data adam.adae;\n\
            set sdtm.ae;\n\
            if usubjid in (\"ABC-001-045\", \"ABC-002-011\") then aesev = \"MILD\";\n\
         run;\n",
    );

    assert_eq!(found.len(), 1, "one card");
    assert_eq!(
        found[0].instances.len(),
        2,
        "both subjects: {:?}",
        found[0].instances
    );
}

#[test]
fn a_macro_variable_is_not_a_hardcoded_subject() {
    // The near-miss that matters most: this is how a parameterised program is
    // written, and firing on it would make the rule useless immediately.
    let found = findings(
        "data work.one;\n\
            set adam.adsl;\n\
            where usubjid = \"&subject\";\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn building_the_identifier_is_not_hardcoding_it() {
    // How every SDTM program starts.
    let found = findings(
        "data sdtm.dm;\n\
            set raw.demog;\n\
            usubjid = catx(\"-\", studyid, siteid, subjid);\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_test_for_missing_is_not_a_subject() {
    let found = findings(
        "data work.check;\n\
            set sdtm.dm;\n\
            if usubjid = \"\" then put \"no subject\";\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_ordinary_string_comparison_is_left_alone() {
    // Nothing here is a subject, and the rule must not become "any literal".
    let found = findings(
        "data adam.advs;\n\
            set sdtm.vs;\n\
            if sex = \"M\" then flag = 1;\n\
            where paramcd = \"SYSBP\";\n\
         run;\n",
    );

    assert!(found.is_empty(), "{found:?}");
}
