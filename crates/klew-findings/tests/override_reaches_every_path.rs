//! A severity override applies to a check whatever it did.
//!
//! The checklist groups by importance, so the level on a `CheckSummary` decides
//! which band a row appears in. The override was read after the two early
//! returns — disabled, and cannot-check — so those rows carried the shipped
//! default instead, and a study that had deliberately downgraded a rule found
//! it back under Critical the moment the rule had nothing to look at.

mod common;

use common::{context_for, load_files};
use klew_model::Severity;

fn checks(overrides: &[(&str, Severity)], disabled: Vec<String>) -> Vec<klew_model::CheckSummary> {
    // One plain program: no logs, no driver, no comparisons — so most of the
    // rules that can skip, do.
    let project = load_files(
        vec![(
            "programs/01_build.sas".to_string(),
            b"data adam.adsl;\n   set sdtm.dm;\nrun;\n".to_vec(),
        )],
        None,
        0,
    );
    let mut context = context_for(&project, Default::default(), disabled);
    for (rule, severity) in overrides {
        context
            .severity_overrides
            .insert((*rule).to_string(), *severity);
    }
    klew_findings::evaluate_with_checks(&context).1
}

fn level(checks: &[klew_model::CheckSummary], rule: &str) -> Severity {
    checks
        .iter()
        .find(|c| c.rule.as_str() == rule)
        .expect("rule is in the registry")
        .severity
}

#[test]
fn an_override_applies_to_a_check_that_could_not_look() {
    // LOG001 ships Critical and skips here, because no logs were given.
    let plain = checks(&[], Vec::new());
    assert_eq!(level(&plain, "LOG001"), Severity::Critical);

    let downgraded = checks(&[("LOG001", Severity::Low)], Vec::new());
    assert_eq!(
        level(&downgraded, "LOG001"),
        Severity::Low,
        "a skipped check must carry the study's level, not the shipped one"
    );
}

#[test]
fn an_override_applies_to_a_check_that_was_switched_off() {
    let downgraded = checks(&[("DEAD001", Severity::Info)], vec!["DEAD001".to_string()]);

    let check = downgraded
        .iter()
        .find(|c| c.rule.as_str() == "DEAD001")
        .expect("in the registry");
    assert!(!check.ran, "it was switched off");
    assert_eq!(check.severity, Severity::Info);
}

#[test]
fn an_override_still_applies_to_a_check_that_ran() {
    // The near-miss: the path that always worked must keep working.
    let downgraded = checks(&[("DOC001", Severity::Info)], Vec::new());
    let check = downgraded
        .iter()
        .find(|c| c.rule.as_str() == "DOC001")
        .expect("in the registry");

    assert!(check.ran);
    assert_eq!(check.severity, Severity::Info);
}
