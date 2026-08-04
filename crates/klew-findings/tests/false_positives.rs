//! `clean_study` is deliberately good code containing every rule's trigger in
//! a legitimate form. A rule that fires here fires on every well-run study,
//! and a checker that cries wolf on good code gets switched off in a week.
//!
//! The bar, from `clean_study/README.md`: no finding above Info.

mod common;

use common::{findings, load, only};
use klew_model::Severity;

#[test]
fn clean_study_produces_nothing_above_info() {
    let project = load("clean_study");
    let found = findings(&project);

    let loud: Vec<String> = found
        .iter()
        .filter(|f| f.severity > Severity::Info)
        .map(|f| {
            format!(
                "  [{:?}] {} — {}\n      {}",
                f.severity,
                f.rule.as_str(),
                f.title,
                f.detail
            )
        })
        .collect();

    assert!(
        loud.is_empty(),
        "{} finding(s) above Info on deliberately good code:\n{}",
        loud.len(),
        loud.join("\n")
    );
}

#[test]
fn the_indirectly_called_macro_is_not_reported_dead() {
    // %ae_body is passed by name to %standard_output and invoked as `%&report`,
    // so no literal call token exists. DEAD001 may report it — the wording has
    // to hold open that Klew cannot see such a call — but not as a defect.
    let project = load("clean_study");
    let dead = only(&findings(&project), "DEAD001");

    for finding in &dead {
        assert!(
            finding.severity <= Severity::Info || !finding.title.contains("AE_BODY"),
            "an indirectly called macro must not be asserted dead: {}",
            finding.detail
        );
    }
}

#[test]
fn a_centralised_path_is_not_flagged_the_way_a_scattered_one_is() {
    // clean_study puts its one path in config/study_setup.sas and reads the
    // root from the environment; messy_study scatters absolute paths through
    // derivation code. The second is the problem HARD001 exists for.
    let clean = only(&findings(&load("clean_study")), "HARD001");
    let messy = only(&findings(&load("messy_study")), "HARD001");

    assert!(
        messy.len() > clean.len(),
        "messy_study has more hardcoded paths ({}) than clean_study ({})",
        messy.len(),
        clean.len()
    );
}

#[test]
fn sorting_by_different_keys_is_not_a_redundant_sort() {
    let project = load("clean_study");
    assert!(
        only(&findings(&project), "EFF001").is_empty(),
        "no dataset here is sorted twice by the same keys"
    );
}

#[test]
fn documented_programs_and_macros_stay_quiet() {
    let project = load("clean_study");
    let found = findings(&project);

    assert!(only(&found, "DOC001").is_empty(), "every file has a header");
    assert!(
        only(&found, "DOC002").is_empty(),
        "both macros carry purpose, parameters and an example"
    );
    assert!(only(&found, "DOC003").is_empty());
}

#[test]
fn simple_study_raises_nothing_serious() {
    // Not a false-positive control — simple_study writes its libname paths
    // literally, so HARD001 fires there and is right to. What would be wrong
    // is anything High or Critical on eight small, fully-resolvable programs.
    let project = load("simple_study");
    let serious: Vec<String> = findings(&project)
        .iter()
        .filter(|f| f.severity >= Severity::High)
        .map(|f| format!("  [{:?}] {} — {}", f.severity, f.rule.as_str(), f.title))
        .collect();

    assert!(
        serious.is_empty(),
        "on the golden baseline:\n{}",
        serious.join("\n")
    );
}

#[test]
fn adsl_feeding_every_table_is_not_a_finding() {
    // R28. ADSL is read by ten programs in abc001_study because that is what
    // ADSL is for — every study of this design looks like this. Firing High
    // here teaches a reader that High is noise, which then hides the circular
    // dependency that is real.
    let project = load("abc001_study");
    let hubs = only(&findings(&project), "RISK001");

    for finding in &hubs {
        assert!(
            !finding.title.contains("ADSL"),
            "ADSL doing its job is not a single point of failure: {}",
            finding.title
        );
    }
}

#[test]
fn a_utility_macro_everything_calls_is_still_a_finding() {
    // The trigger half, and the line the exclusion must not cross.
    // %ASSERT_EXISTS breaks twelve places if it is wrong, and nothing about
    // the study's design requires that.
    let project = load("abc001_study");
    let hubs = only(&findings(&project), "RISK001");

    assert!(
        hubs.iter().any(|f| f.title.contains("ASSERT_EXISTS")),
        "a widely-called utility macro is a real single point of failure: {:?}",
        hubs.iter().map(|f| &f.title).collect::<Vec<_>>()
    );
}

/// The setup folder is where a path *should* be written down, and HARD001
/// reporting it there told studies off for doing the thing the rule's own
/// remedy recommends: set the root once, in one place.
#[test]
fn a_hardcoded_path_in_the_setup_folder_is_not_a_finding() {
    use klew_model::{Area, Layout};

    let project = load("abc001_study");

    // Without a known layout the rule cannot tell setup from anything else,
    // and must keep reporting — an unrecognised structure is not a licence to
    // go quiet.
    let unknown = common::context_for(&project, Default::default(), Vec::new());
    let before = only(&klew_findings::evaluate(&unknown), "HARD001");
    assert!(
        !before.is_empty(),
        "study_setup.sas hardcodes /prod/studies/abc001/..."
    );

    let mut known = common::context_for(&project, Default::default(), Vec::new());
    known.layout = Layout::new([(Area::Setup, "config".to_string())]);
    let after = only(&klew_findings::evaluate(&known), "HARD001");

    // What survives is the one path outside setup: an ad-hoc program pointing
    // at somebody's own Documents folder, which is exactly the case the rule
    // exists for.
    assert_eq!(after.len(), 1, "one path survives, in 91_adhoc_review.sas");
    assert!(
        after[0].title.contains("jsmith"),
        "the surviving path is the ad-hoc one: {}",
        after[0].title
    );
}

/// A macro's own parameters are not a traceability gap. `%macro sortit(data=,
/// out=); data &out; set &data; run; %mend;` is how every shared macro in every
/// study is written — the names are unresolvable *inside the body* because the
/// macro is generic, which is the point of it.
///
/// Before this, abc001 reported 23 of these and one real gap. Twenty-two rows
/// of "lineage could not be followed" against correct code is how a reader
/// learns to skip the whole card, taking the real one with it.
#[test]
fn a_macro_parameter_inside_its_own_body_is_not_a_lineage_gap() {
    let project = load("abc001_study");
    let found = only(&findings(&project), "TRACE001");

    // A single occurrence is not aggregated, so the name is on the title.
    let named: Vec<String> = found
        .iter()
        .flat_map(|f| {
            if f.instances.is_empty() {
                vec![f.title.clone()]
            } else {
                f.instances.iter().map(|i| i.label.clone()).collect()
            }
        })
        .collect();

    for text in &named {
        for param in ["&data", "&out", "&ds", "&denom"] {
            assert!(
                !text.contains(param),
                "{param} is a parameter of the macro it appears in: {text}"
            );
        }
    }

    // What must survive: a macro variable nothing in the study ever assigns.
    // That one is worth a look — either it comes from outside the scanned
    // folder, or the name is a typo and the step reads an empty dataset.
    assert_eq!(named.len(), 1, "one real gap remains: {named:?}");
    assert!(
        named[0].contains("&evtsrc"),
        "the genuine gap must still be reported: {named:?}"
    );
}
