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
    // literally and declares no layout, so HARD001 fires there and is right
    // to. It is excluded by name rather than by severity: the rule moved to
    // High when a path that only works on one machine became a
    // reproducibility finding rather than a tidiness one, and that is the
    // right level. What would still be wrong is anything *else* High or
    // Critical on eight small, fully-resolvable programs.
    let project = load("simple_study");
    let serious: Vec<String> = findings(&project)
        .iter()
        .filter(|f| f.severity >= Severity::High)
        .filter(|f| f.rule.as_str() != "HARD001")
        .map(|f| format!("  [{:?}] {} — {}", f.severity, f.rule.as_str(), f.title))
        .collect();

    assert!(
        serious.is_empty(),
        "on the golden baseline:\n{}",
        serious.join("\n")
    );

    // And the exclusion is not hiding an empty result: the one it excuses is
    // present, so a change that silenced HARD001 altogether would show up.
    assert!(
        findings(&project)
            .iter()
            .any(|f| f.rule.as_str() == "HARD001"),
        "simple_study's literal libname paths are still reported"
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
fn a_utility_macro_everything_calls_is_not_a_finding() {
    // This test used to assert the opposite, and the premise was wrong.
    //
    // %ASSERT_EXISTS is called from 32 places, %STD_TITLES and the style
    // macros from 13 each. None of them writes data, so none can put a wrong
    // number in an output — if %STD_TITLES breaks, every table has a wrong
    // title and somebody notices before lunch.
    //
    // Five findings saying "your shared code is shared" sat above the two that
    // matter, and a reader who scrolls past five Highs scrolls past the sixth.
    // The measurement was wrong, not the threshold: fan-in on a utility macro
    // counts how widely a good idea was reused (D040).
    let project = load("abc001_study");
    let hubs = only(&findings(&project), "RISK001");

    for utility in ["ASSERT_EXISTS", "STD_TITLES", "STD_FOOTNOTES", "STYLE_OPEN"] {
        assert!(
            !hubs.iter().any(|f| f.title.contains(utility)),
            "%{utility} writes no data and cannot make a number wrong: {:?}",
            hubs.iter().map(|f| &f.title).collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_macro_that_writes_data_is_still_a_finding() {
    // The line the exclusion must not cross. A macro that derives a variable
    // and is called from many places is exactly what RISK001 means: one
    // mistake, many results, and nothing in the output pointing back.
    use klew_model::{EntityKind, Severity};

    let project = load("abc001_study");
    let mut context = common::context_for(&project, Default::default(), Vec::new());

    // Threshold lowered so the fixture's data-writing macros qualify. The
    // point under test is *which* macros are eligible, not the count at which
    // they become interesting.
    context
        .thresholds
        .0
        .insert("RISK001.fan_in_threshold".to_string(), 2.0);

    let hubs = only(&klew_findings::evaluate(&context), "RISK001");
    let named: Vec<&String> = hubs.iter().map(|f| &f.title).collect();

    let writes_data = context
        .graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Macro)
        .any(|e| named.iter().any(|t| t.contains(&e.name)));

    assert!(
        writes_data,
        "some data-writing macro must qualify once the bar is low enough: {named:?}"
    );
    // One severity, and it is the one the rule declares. This asserted High or
    // above while `default_severity` said Medium, so the checklist row
    // understated every finding beneath it. How widely a mistake reaches is on
    // the row as a fan-in count, which is a number a reader can weigh rather
    // than a badge they have to trust.
    assert!(
        hubs.iter().all(|f| f.severity == Severity::Medium),
        "{:?}",
        hubs.iter()
            .map(|f| (&f.title, f.severity))
            .collect::<Vec<_>>()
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

    // What survives is outside setup, and all of it is in the ad-hoc program:
    // one libname pointing at somebody's own Documents folder, and one
    // re-pointing ADAM at a pre-lock archive. Both are exactly the case the
    // rule exists for — a path written where the derivation logic lives, not
    // where the study's configuration does.
    // HARD001 aggregates per rule, so the two surviving paths arrive as one
    // finding carrying both.
    assert_eq!(after.len(), 1, "one aggregated finding");
    let paths: Vec<&str> = after[0]
        .instances
        .iter()
        .map(|i| i.label.as_str())
        .collect();

    assert_eq!(paths.len(), 2, "two paths survive: {paths:?}");
    assert!(
        paths.iter().any(|p| p.contains("jsmith")),
        "the personal folder survives: {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.contains("archive")),
        "the pre-lock archive libname survives: {paths:?}"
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
