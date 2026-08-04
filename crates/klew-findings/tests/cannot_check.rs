//! A check that could not look must not report a pass.
//!
//! RISK006 reads the driver's `%include` order and compares it against the
//! graph. It needs a driver: a program with several includes that writes no
//! data. A study run from a shell script, from an interactive submit, or whose
//! driver also builds a dataset has none — and the rule returned no findings,
//! which the report printed as `pass`.
//!
//! That is the worst failure a checker has. "We looked and it is fine" and "we
//! could not look" are different sentences, and the second one has to survive
//! all the way to the page. It is the most severe rule in the tool, and the
//! studies most likely to have no recognisable driver are exactly the ones
//! least likely to be running in a controlled order.

mod common;

use common::{context_for, load_files};

fn checks(files: Vec<(&str, &str)>) -> Vec<klew_model::CheckSummary> {
    let project = load_files(
        files
            .into_iter()
            .map(|(name, body)| (name.to_string(), body.as_bytes().to_vec()))
            .collect(),
        None,
        0,
    );
    let context = context_for(&project, Default::default(), Vec::new());
    klew_findings::evaluate_with_checks(&context).1
}

fn risk006(checks: &[klew_model::CheckSummary]) -> &klew_model::CheckSummary {
    checks
        .iter()
        .find(|c| c.rule.as_str() == "RISK006")
        .expect("RISK006 is in the registry")
}

#[test]
fn with_no_driver_the_order_check_says_it_could_not_look() {
    // Two ordinary programs and nothing that runs them.
    let found = checks(vec![
        (
            "programs/01_build.sas",
            "data adam.adsl;\n   set sdtm.dm;\nrun;\n",
        ),
        ("programs/02_use.sas", "proc print data=adam.adsl;\nrun;\n"),
    ]);
    let check = risk006(&found);

    assert!(
        !check.ran,
        "no driver means the run order was never checked, not that it was fine"
    );
    assert_eq!(check.instances, 0);
    assert!(
        check
            .skipped_because
            .as_deref()
            .is_some_and(|why| why.contains("driver")),
        "and the report is told why: {:?}",
        check.skipped_because
    );
}

#[test]
fn with_a_driver_the_check_runs_and_can_pass() {
    // The near-miss for the skip: a real driver, correctly ordered. `ran` is
    // true and the count is zero, which is a pass and must stay one — a skip
    // that swallowed the clean case would be worse than the bug it fixes.
    let found = checks(vec![
        (
            "programs/00_run_all.sas",
            "%include \"programs/01_build.sas\";\n\
             %include \"programs/02_use.sas\";\n\
             %include \"programs/03_more.sas\";\n",
        ),
        (
            "programs/01_build.sas",
            "data adam.adsl;\n   set sdtm.dm;\nrun;\n",
        ),
        ("programs/02_use.sas", "proc print data=adam.adsl;\nrun;\n"),
        ("programs/03_more.sas", "proc freq data=adam.adsl;\nrun;\n"),
    ]);
    let check = risk006(&found);

    assert!(check.ran, "a driver is present, so the check ran");
    assert_eq!(check.instances, 0, "and this driver is in the right order");
    assert!(check.skipped_because.is_none());
}

#[test]
fn a_driver_in_the_wrong_order_is_still_found() {
    // The rule itself, unchanged: the reader is included before the program
    // that builds what it reads.
    let found = checks(vec![
        (
            "programs/00_run_all.sas",
            "%include \"programs/02_use.sas\";\n\
             %include \"programs/01_build.sas\";\n\
             %include \"programs/03_more.sas\";\n",
        ),
        (
            "programs/01_build.sas",
            "data adam.adsl;\n   set sdtm.dm;\nrun;\n",
        ),
        ("programs/02_use.sas", "proc print data=adam.adsl;\nrun;\n"),
        ("programs/03_more.sas", "proc freq data=adam.adsl;\nrun;\n"),
    ]);
    let check = risk006(&found);

    assert!(check.ran);
    assert_eq!(check.instances, 1, "02 reads what 01 has not built yet");
}
