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
fn deliberate_second_reads_do_not_fire_eff002() {
    // clean_study reads WORK.TEAE twice on purpose, and says why in a comment.
    // Two reads is ordinary; the default threshold is three for this reason.
    let project = load("clean_study");
    assert!(
        only(&findings(&project), "EFF002").is_empty(),
        "two reads of one dataset is normal clinical code"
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
