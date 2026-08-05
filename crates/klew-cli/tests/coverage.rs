//! Every rule fires on XYZ001, and every near-miss stays silent.
//!
//! `abc001_study` exercises 22 of the 42 rules. The other 20 were covered only
//! by their own `fixtures/rules/` pair — a file written to trigger one rule and
//! nothing else — which proves the detector works on the shape it was written
//! for and says nothing about whether it survives a real study.
//!
//! XYZ001 is a whole study: raw extract through SDTM and ADaM to the tables,
//! listings and figures of a submission. Every rule fires on it from a cause a
//! clinical programmer would recognise. So a rule that quietly stops working —
//! the way RISK001 did for months, testing a graph edge that never exists —
//! fails here instead of going unnoticed.
//!
//! The fixture earned this on its first parse: `%assert_exists(data=, minobs=1)`
//! was reported as a derivation macro, because the body scan read a parameter
//! called `data` as a DATA step. That is the archetypal utility macro, the one
//! D040 exists to exclude, firing again through the fix written to stop it.

use std::{collections::BTreeSet, path::PathBuf};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/projects/xyz001_study")
}

/// The whole pipeline the CLI runs: discovery, klew.toml, logs and artifacts.
///
/// Not the klew-findings test harness. That loads .sas files and nothing else,
/// so eight rules that read what a run left behind had no logs, no listings
/// and no output folder to look at — and every deliverable in this study is
/// opened by %make_table, which only [[outputs.macros]] in klew.toml makes
/// visible. A coverage test on a study has to run the study the way a user does.
fn audit() -> klew_model::AuditResult {
    let root = fixture();
    let (files, other, _) = klew_cli::discover::discover_all(&root);
    let config = klew_cli::config::Config::load_from_project(&root).expect("klew.toml");

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            baseline: Default::default(),
            logs: Some(root.join("logs")),
            other_paths: other,
        },
    )
}

#[test]
fn every_rule_fires_somewhere_in_a_real_study() {
    let report = audit();
    let findings = &report.findings;
    let checks = &report.checks;

    let fired: BTreeSet<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
    let registered: BTreeSet<&str> = checks.iter().map(|c| c.rule.as_str()).collect();

    let silent: Vec<&&str> = registered.difference(&fired).collect();

    assert!(
        silent.is_empty(),
        "{} of {} rules produce nothing on a whole study: {:?}\n\
         Either the study needs the case planted, or the rule has stopped working.",
        silent.len(),
        registered.len(),
        silent
    );
}

#[test]
fn no_check_is_skipped_on_a_study_that_has_everything() {
    // XYZ001 has logs, listings, an output folder, comparisons and a driver,
    // so nothing here has an excuse to say it could not look. A skip on this
    // fixture means a `cannot_check` guard is testing the wrong thing.
    let report = audit();
    let checks = &report.checks;

    let skipped: Vec<(&str, &str)> = checks
        .iter()
        .filter(|c| !c.ran)
        .map(|c| (c.rule.as_str(), c.skipped_because.as_deref().unwrap_or("")))
        .collect();

    assert!(skipped.is_empty(), "{skipped:?}");
}

/// A finding must name the file it is about, so a near-miss assertion can be
/// written against the whole report rather than one rule's rows.
fn mentions(findings: &[klew_model::Finding], rule: &str, needle: &str) -> bool {
    findings
        .iter()
        .filter(|f| f.rule.as_str() == rule)
        .any(|f| {
            f.title.contains(needle)
                || f.instances.iter().any(|i| i.label.contains(needle))
                || f.locations.iter().any(|_| f.detail.contains(needle))
        })
}

#[test]
fn the_utility_macros_are_not_single_points_of_failure() {
    // %assert_exists is called from nearly every program in the study and
    // creates nothing. %std_titles and %std_foot set titles. However widely
    // they are called, a mistake in one cannot put a wrong number anywhere.
    let report = audit();
    let findings = &report.findings;

    for utility in ["ASSERT_EXISTS", "STD_TITLES", "STD_FOOT", "PCT", "BIG_N"] {
        assert!(
            !mentions(findings, "RISK001", utility),
            "%{utility} writes no data: {:?}",
            findings
                .iter()
                .filter(|f| f.rule.as_str() == "RISK001")
                .map(|f| &f.title)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn an_idiomatic_merge_with_one_in_flag_is_not_reported() {
    // `merge work.mh_coded (in = inmh) sdtm.dm (keep = ...)` — the flag is on
    // the side whose absence means something and the other side does not need
    // one. That is most of the merges in any study.
    let report = audit();
    let findings = &report.findings;

    assert!(
        !mentions(findings, "SAFE011", "22_mh"),
        "one IN= on the side that matters is idiomatic"
    );
}

#[test]
fn independent_qc_written_a_different_way_is_not_a_copy() {
    // qc_adae.sas is written in SQL against the specification, deliberately not
    // in the shape of the production DATA step. It is the control for QC010:
    // if this reads as a copy, the measure is matching structure rather than
    // shared code.
    let report = audit();
    let findings = &report.findings;

    assert!(
        !mentions(findings, "QC010", "qc_adae"),
        "an independent rebuild is the thing QC010 exists to reward"
    );
    // And the copied one is still caught, so the rule is not simply quiet.
    assert!(
        mentions(findings, "QC010", "qc_advs"),
        "qc_advs.sas is 82% the production program"
    );
}

#[test]
fn a_resolvable_include_is_neither_missing_nor_external() {
    // The two mutually-including macro files use relative paths that resolve.
    // They are RISK003's finding and must not also be TRACE002's or TRACE006's.
    let report = audit();
    let findings = &report.findings;

    for rule in ["TRACE002", "TRACE006"] {
        assert!(
            !mentions(findings, rule, "m_shared_"),
            "{rule} reported an include that resolves"
        );
    }
    assert!(
        mentions(findings, "RISK003", "m_shared_"),
        "the cycle itself is still reported"
    );
}

#[test]
fn building_usubjid_is_not_hardcoding_a_subject() {
    // `catx("-", STUDYID, SITEID, SUBJID)` opens every SDTM program in the
    // study. HARD003 firing there would make it unusable on day one.
    let report = audit();
    let findings = &report.findings;

    assert!(
        !mentions(findings, "HARD003", "10_dm"),
        "10_dm.sas builds USUBJID, it does not name a subject"
    );
    assert_eq!(
        findings
            .iter()
            .filter(|f| f.rule.as_str() == "HARD003")
            .flat_map(|f| f.instances.iter())
            .count(),
        2,
        "the two planted subjects, and only those"
    );
}

#[test]
fn the_iso_8601_formats_are_not_undefined_study_formats() {
    // Every --DTC variable in the study is read with is8601da. or e8601dt.
    // These are built in, and reporting them made FMT002 80% noise.
    let report = audit();
    let findings = &report.findings;

    for builtin in ["IS8601", "E8601", "B8601", "YYMMDD"] {
        assert!(
            !mentions(findings, "FMT002", builtin),
            "{builtin} is a SAS format"
        );
    }
}

#[test]
fn a_data_null_writing_a_csv_is_not_generated_code() {
    // The ad-hoc exports a CSV. TRACE005 is about a program that writes SAS
    // and runs it, which is a different and much rarer thing.
    let report = audit();
    let findings = &report.findings;

    assert!(
        !mentions(findings, "TRACE005", "relab_request"),
        "exporting data is not generating code"
    );
}

#[test]
fn the_study_is_the_performance_fixture() {
    // ROADMAP targets 100 programs under two seconds. This is 107 with logs,
    // listings and an output folder attached, so the assertion is deliberately
    // loose — it is here to catch an order-of-magnitude regression, not to
    // measure a machine.
    let started = std::time::Instant::now();
    let _ = audit();
    let elapsed = started.elapsed();

    assert!(
        elapsed.as_secs() < 10,
        "parsing and judging 107 programs took {elapsed:?}"
    );
}
