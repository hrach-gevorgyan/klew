//! The sweep after the first three: every rule that can be starved of its
//! input says so instead of passing.
//!
//! Seven rules were fixed one at a time as each was noticed. Scanning the other
//! thirty-eight for the same shape — a whole-rule early return, or an input
//! that can legitimately be empty — turned up six more. This file is the pair
//! of tests each of them needs: starved, it reports a skip with a reason;
//! fed, it runs and still finds what it always found.
//!
//! The second half is the one that matters. A skip that swallowed real
//! findings would be a worse bug than the silent pass it replaced.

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

fn check<'a>(checks: &'a [klew_model::CheckSummary], rule: &str) -> &'a klew_model::CheckSummary {
    checks
        .iter()
        .find(|c| c.rule.as_str() == rule)
        .expect("rule is in the registry")
}

const PLAIN: &str = "data adam.adsl;\n   set sdtm.dm;\nrun;\n";

#[test]
fn the_comparison_rules_skip_when_the_study_runs_no_comparison() {
    let found = checks(vec![("programs/01_build.sas", PLAIN)]);

    for rule in ["QC010", "QC020"] {
        let check = check(&found, rule);
        assert!(
            !check.ran,
            "{rule} judged comparisons that do not exist and called it a pass"
        );
        assert!(
            check
                .skipped_because
                .as_deref()
                .is_some_and(|why| why.contains("PROC COMPARE")),
            "{rule} says why: {:?}",
            check.skipped_because
        );
    }
}

#[test]
fn the_comparison_rules_run_when_there_is_a_comparison() {
    // Fed: one narrowed compare. All three run, and QC020 still reports it.
    let found = checks(vec![
        ("programs/01_build.sas", PLAIN),
        (
            "qc/30_qc_adsl.sas",
            "proc compare base=work.prod compare=qc.adsl criterion=1e-8 listall;\nrun;\n",
        ),
    ]);

    for rule in ["QC010", "QC020"] {
        assert!(
            check(&found, rule).ran,
            "{rule} has a comparison to judge and must not skip"
        );
    }
    assert_eq!(
        check(&found, "QC020").instances,
        1,
        "and the finding it always made is still there"
    );
}

#[test]
fn the_unreached_program_rule_skips_when_there_is_no_driver() {
    // Same precondition as RISK006, in the same file, missed the first time.
    // Without a driver every program is unreached and none of them is a
    // finding — so it reported a pass.
    let found = checks(vec![
        ("programs/01_build.sas", PLAIN),
        ("programs/02_use.sas", "proc print data=adam.adsl;\nrun;\n"),
    ]);
    let check = check(&found, "DEAD004");

    assert!(!check.ran);
    assert!(
        check
            .skipped_because
            .as_deref()
            .is_some_and(|why| why.contains("driver")),
        "{:?}",
        check.skipped_because
    );
}

#[test]
fn the_unreached_program_rule_runs_when_there_is_a_driver() {
    let found = checks(vec![
        (
            "programs/00_run_all.sas",
            "%include \"programs/01_build.sas\";\n%include \"programs/02_use.sas\";\n",
        ),
        ("programs/01_build.sas", PLAIN),
        ("programs/02_use.sas", "proc print data=adam.adsl;\nrun;\n"),
        (
            "programs/99_orphan.sas",
            "proc freq data=adam.adsl;\nrun;\n",
        ),
    ]);
    let check = check(&found, "DEAD004");

    assert!(
        check.ran,
        "a driver is present: {:?}",
        check.skipped_because
    );
    assert_eq!(check.instances, 1, "99_orphan.sas is reached by nothing");
}

#[test]
fn a_missing_file_date_costs_a_clause_not_the_finding() {
    // This asserted that RISK004 skipped when no file carried a modification
    // time, which was right for a rule whose whole subject was age: refusing
    // to guess and then reporting "nothing is stale" would have been a claim
    // it never earned.
    //
    // RISK004 is now part of RISK002, and age is one clause on the row rather
    // than the finding itself. So the same checkout — `load_files(.., None,
    // ..)`, an archive or a CI checkout with no times — must cost that clause
    // and nothing else. Skipping the whole check here would hide a complex,
    // uncommented program because the filesystem was unhelpful.
    let found = checks(vec![("programs/01_build.sas", PLAIN)]);
    let check = check(&found, "RISK002");

    assert!(
        check.ran,
        "complexity and comments are both readable without a file date: {:?}",
        check.skipped_because
    );
}
