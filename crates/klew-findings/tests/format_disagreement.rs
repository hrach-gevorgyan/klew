//! FMT001 reports formats that disagree, not formats defined twice.
//!
//! The rule counted definition sites and reported any name with more than one.
//! Its own remedy gave that away — "Compare the value lists. If they agree,
//! delete all but one" — the tool asking the reader to perform the check the
//! tool is named after.
//!
//! A shared format catalogue included from two places, or a `proc format`
//! repeated verbatim so a program can be submitted on its own, is ordinary and
//! nothing depends on which one runs last. What matters is `$AGEGRP` with six
//! values in one file and five in another: there, which definition ran last
//! decides what a table says, and neither file mentions the other.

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
    only(&klew_findings::evaluate(&context), "FMT001")
}

const SEXF: &str = "proc format;\n\
                    value $sexf\n\
                       \"M\" = \"Male\"\n\
                       \"F\" = \"Female\";\n\
                    run;\n";

#[test]
fn two_definitions_that_disagree_are_reported() {
    let found = findings(vec![
        ("programs/10_setup.sas", SEXF),
        (
            "programs/20_tables.sas",
            "proc format;\n\
                value $sexf\n\
                   \"M\" = \"Male\"\n\
                   \"F\" = \"Female\"\n\
                   \"U\" = \"Unknown\";\n\
             run;\n",
        ),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].title.contains("$SEXF"),
        "and it names the format: {}",
        found[0].title
    );
}

#[test]
fn different_labels_for_the_same_codes_are_reported() {
    // The case a value *count* cannot see. Both define two values; a table
    // built with one says "Male" and with the other says "M".
    let found = findings(vec![
        ("programs/10_setup.sas", SEXF),
        (
            "programs/20_tables.sas",
            "proc format;\n\
                value $sexf\n\
                   \"M\" = \"M\"\n\
                   \"F\" = \"F\";\n\
             run;\n",
        ),
    ]);

    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn the_same_definition_in_two_places_is_not_a_disagreement() {
    // The near-miss that matters most: a shared catalogue included twice, or a
    // proc format repeated so a program can be submitted standalone. Nothing
    // depends on which runs last, because they are the same.
    let found = findings(vec![
        ("programs/10_setup.sas", SEXF),
        ("programs/20_tables.sas", SEXF),
    ]);

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn spacing_and_case_do_not_make_a_disagreement() {
    let found = findings(vec![
        ("programs/10_setup.sas", SEXF),
        (
            "programs/20_tables.sas",
            "proc format;\n\
                VALUE $SEXF\n\
                    \"M\"=\"Male\"   \"F\"=\"Female\";\n\
             run;\n",
        ),
    ]);

    assert!(
        found.is_empty(),
        "the same format written differently is still the same format: {found:?}"
    );
}

#[test]
fn a_format_defined_once_is_never_reported() {
    let found = findings(vec![("programs/10_setup.sas", SEXF)]);
    assert!(found.is_empty(), "{found:?}");
}
