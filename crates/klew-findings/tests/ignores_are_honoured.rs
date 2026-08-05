//! An ignore that is accepted must take effect, or say it matched nothing.
//!
//! `[rules.DOC001] ignore_entities = ["programs/legacy.sas"]` parsed cleanly,
//! appeared in the report's own configuration snapshot, and did nothing:
//! nineteen of the forty-five rules never asked whether an entity was ignored.
//! A study could carry a suppression list for years, see it echoed back in
//! every report, and be reading findings it believed it had switched off.
//!
//! Suppression is applied centrally now, once, after a rule has run — so a new
//! rule cannot forget to honour it, which is how the nineteen happened.

mod common;

use common::{context_for, load_files};

fn run(
    files: Vec<(&str, &str)>,
    ignores: &[(&str, &[&str])],
) -> (Vec<klew_model::Finding>, Vec<klew_model::CheckSummary>) {
    let project = load_files(
        files
            .into_iter()
            .map(|(name, body)| (name.to_string(), body.as_bytes().to_vec()))
            .collect(),
        None,
        0,
    );
    let mut context = context_for(&project, Default::default(), Vec::new());
    for (rule, names) in ignores {
        context.ignores.insert(
            (*rule).to_string(),
            names.iter().map(|n| (*n).to_string()).collect(),
        );
    }
    klew_findings::evaluate_with_checks(&context)
}

fn count(checks: &[klew_model::CheckSummary], rule: &str) -> u32 {
    checks
        .iter()
        .find(|c| c.rule.as_str() == rule)
        .expect("in the registry")
        .instances
}

const NO_HEADER: &str = "data adam.adsl;\n   set sdtm.dm;\nrun;\n";

#[test]
fn a_rule_that_never_asked_now_honours_its_ignore_list() {
    // DOC001 is one of the nineteen. Both files lack a header; one is ignored.
    let (_, before) = run(
        vec![
            ("programs/01_plain.sas", NO_HEADER),
            ("programs/02_legacy.sas", NO_HEADER),
        ],
        &[],
    );
    assert_eq!(count(&before, "DOC001"), 2, "both files lack a header");

    let (_, after) = run(
        vec![
            ("programs/01_plain.sas", NO_HEADER),
            ("programs/02_legacy.sas", NO_HEADER),
        ],
        &[("DOC001", &["programs/02_legacy.sas"])],
    );
    assert_eq!(
        count(&after, "DOC001"),
        1,
        "the ignored file is gone and the other one is not"
    );
}

#[test]
fn a_rule_that_always_asked_still_works() {
    // The near-miss. DEAD001 has honoured its ignores from the start, by
    // asking inside the rule. Applying suppression centrally as well must not
    // double-count, drop the wrong thing, or change what it did.
    let dead = "%macro unused_thing();\n   %put nothing;\n%mend;\n";

    let (_, before) = run(vec![("programs/02_dead.sas", dead)], &[]);
    assert!(count(&before, "DEAD001") >= 1);

    let (_, after) = run(
        vec![("programs/02_dead.sas", dead)],
        &[("DEAD001", &["UNUSED_THING"])],
    );
    assert_eq!(count(&after, "DEAD001"), 0);
}

#[test]
fn an_ignore_that_matches_nothing_is_reported_rather_than_swallowed() {
    // The other half of the promise. A typo in a suppression list leaves a
    // study believing a rule is switched off while it keeps firing, and
    // nothing on the page says otherwise — the same failure as the silent
    // pass, one config file further out.
    let (_, checks) = run(
        vec![("programs/01_plain.sas", NO_HEADER)],
        &[("DOC001", &["programs/typo_no_such_file.sas"])],
    );

    let check = checks
        .iter()
        .find(|c| c.rule.as_str() == "DOC001")
        .expect("in the registry");
    assert_eq!(check.instances, 1, "the real finding still stands");
    assert!(
        check
            .unmatched_ignores
            .iter()
            .any(|name| name.contains("typo_no_such_file")),
        "the entry that matched nothing is named: {:?}",
        check.unmatched_ignores
    );
}
