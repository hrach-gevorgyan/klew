//! TUV-001 is the realistic-study fixture — built for plausibility first, not
//! rule coverage. As of Ext-Phase 4 it also carries the coverage property
//! `xyz001_study` used to: every rule fires on it, each from a cause a
//! clinical programmer would recognise (README.md "Documented quirks" says
//! which). Unlike xyz001, coverage was not the starting design — it is what
//! filling in every gap the realistic build was missing (a driver, logs,
//! more QC, adhoc and archive clutter, a handful of curated real-world
//! mistakes) happened to add up to.
//!
//! At 102 programs / 101 WORK datasets it is still too large to hand-trace
//! into an exact `golden.rs` graph the way `simple_study`/`clean_study` are,
//! so this file does two jobs instead: the coverage tests below (adopted
//! from the deleted `coverage.rs`, which audited `xyz001_study` the same
//! way) and a count-drift tripwire. A count changing here is not
//! necessarily wrong — it means go re-read the report and update both this
//! test and the README together.
//!
//! `klew.toml` (declared layout, roles) and `klew-review.json` (reviewed
//! findings, including one deliberately stale entry) now sit beside the
//! study — closing the gap flagged when `xyz001_study` was removed, since
//! neither config surface was exercised by any fixture until Round 3.
//! `report.findings.len()` and the severity counts below are unaffected:
//! closed/in-review findings stay in the list, marked, per
//! `crates/klew-cli/src/review.rs`'s own design — only the CLI's printed
//! "N things to fix" count (which this test does not read) excludes them.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use klew_model::Severity;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/projects/tuv001_study")
}

fn audit() -> klew_model::AuditResult {
    let root = fixture();
    let (files, other, _) = klew_cli::discover::discover_all(&root);
    let mut config = klew_cli::config::Config::load_from_project(&root)
        .expect("tuv001_study's klew.toml parses");

    // Mirrors `pipeline::run`: several rules (RUN001 among them) are only
    // correct once they know which folder is which. klew.toml now declares
    // the layout outright, so this is a no-op in practice — kept so the
    // harness still does the right thing if the study ever goes back to
    // auto-detection.
    let sas_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    config.layout = klew_cli::layout::resolve(&config.layout, &sas_paths, &other);

    // Mirrors `pipeline::run`'s no-`--review`-flag, no-previous-report case:
    // read klew-review.json straight off the project root. Omitting this
    // was the same silent-divergence shape as the earlier missing `--logs`
    // — the harness quietly never saw the stale-review diagnostic or the
    // closed/in-review findings that Round 3.1 added.
    let reviews = klew_cli::review::ReviewRecord::load(&root)
        .expect("tuv001_study's klew-review.json parses");

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            reviews,
            // LOG001/LOG003 only run where Klew is given a log directory —
            // omitting this silently drops two of the 42 rules from the
            // coverage test below, which is exactly the gap that made this
            // test disagree with a real `klew audit ... --logs ...` run
            // the first time Ext-Phase 4 was checked.
            logs: Some(root.join("output/logs")),
            other_paths: other,
        },
    )
}

#[test]
fn every_rule_fires_somewhere_in_a_real_study() {
    let report = audit();
    let fired: BTreeSet<&str> = report.findings.iter().map(|f| f.rule.as_str()).collect();
    let registered: BTreeSet<&str> = report.checks.iter().map(|c| c.rule.as_str()).collect();

    let silent: Vec<&&str> = registered.difference(&fired).collect();

    assert!(
        silent.is_empty(),
        "{} of {} rules produce nothing on tuv001_study: {:?}\n\
         Either the study needs the case planted, or the rule has stopped working.",
        silent.len(),
        registered.len(),
        silent
    );
}

#[test]
fn no_check_is_skipped_on_a_study_that_has_everything() {
    // tuv001_study has a driver, logs, listings, comparisons and an output
    // folder, so nothing here has an excuse to say it could not look.
    let report = audit();
    let skipped: Vec<(&str, &str)> = report
        .checks
        .iter()
        .filter_map(|c| {
            c.skipped_because
                .as_deref()
                .map(|why| (c.rule.as_str(), why))
        })
        .collect();

    assert!(
        skipped.is_empty(),
        "{} check(s) reported as skipped on a study with everything they need: {:?}",
        skipped.len(),
        skipped
    );
}

#[test]
fn baseline_finding_counts_have_not_drifted() {
    let report = audit();

    let mut by_severity: BTreeMap<Severity, usize> = BTreeMap::new();
    for finding in &report.findings {
        *by_severity.entry(finding.severity).or_default() += 1;
    }

    // README.md "Current baseline", counting both Problems and Limitations
    // (report.findings holds both). 40 Problems (7 Critical/8 High/14
    // Medium/9 Low/2 Info) + 6 Limitations (1 High/2 Medium/3 Info) = 46.
    // Round 4 moved QC010 (a Problem) from High to Medium within that 40 -
    // its similarity ratio to pgm/adam/adcm.sas dropped from 52% to 46%
    // once LABEL statements were added throughout, crossing the rule's own
    // 50% High/Medium threshold (crates/klew-findings/src/rules/
    // safeguards.rs). Confirmed by reading the rule, not assumed.
    assert_eq!(
        by_severity.get(&Severity::Critical).copied().unwrap_or(0),
        7,
        "Critical count drifted from the README-documented baseline"
    );
    assert_eq!(
        by_severity.get(&Severity::High).copied().unwrap_or(0),
        9,
        "High count drifted from the README-documented baseline"
    );
    assert_eq!(
        by_severity.get(&Severity::Medium).copied().unwrap_or(0),
        16,
        "Medium count drifted from the README-documented baseline"
    );
    assert_eq!(
        by_severity.get(&Severity::Low).copied().unwrap_or(0),
        9,
        "Low count drifted from the README-documented baseline"
    );
    assert_eq!(
        by_severity.get(&Severity::Info).copied().unwrap_or(0),
        5,
        "Info count drifted from the README-documented baseline"
    );
    assert_eq!(
        report.findings.len(),
        46,
        "total finding count drifted from the README-documented baseline"
    );
}

#[test]
fn unknown_construct_diagnostics_are_documented() {
    // README.md "Documented quirks": 16 of these are the LIFETEST/PHREG/
    // SGPLOT KNOWN_PROCS gap, 32 are PROC COPY (pgm/transfer/'s XPT
    // builders, one per domain/dataset copied — 23 SDTM + 9 ADaM since
    // Round 3.5 added RELREC and SUPPDM — a second, independently-discovered
    // KNOWN_PROCS gap, not the same one restated). The other 6 are
    // Ext-Phase 4's own planted cases (SAFE020's implicit _LAST_, MAINT001's
    // m_table_shell.sas reading unresolved macro parameters, and
    // TRACE001/TRACE005's qc_by_control_table.sas) — expected, not a new
    // gap, because those rules are documented as built on exactly these
    // diagnostics.
    let report = audit();

    let unknown_construct: Vec<&klew_model::ParseDiagnostic> = report
        .diagnostics
        .iter()
        .filter(|d| d.kind == klew_model::DiagnosticKind::UnknownConstruct)
        .collect();

    let known_gaps = ["PROC LIFETEST", "PROC PHREG", "PROC SGPLOT", "PROC COPY"];
    let planted = [
        "PROC SORT names no input dataset",
        "&dest",
        "&data",
        "&outds",
        "&srcds",
        "code generated at run time",
    ];
    // klew-review.json's deliberately stale entry (Round 3.1) surfaces as its
    // own UnknownConstruct-kind diagnostic, not a distinct kind — surprising
    // on first read, confirmed by running it rather than assumed.
    let stale_review = "no longer matches anything";

    for d in &unknown_construct {
        let is_documented = known_gaps
            .iter()
            .chain(planted.iter())
            .chain(std::iter::once(&stale_review))
            .any(|phrase| d.message.contains(phrase));
        assert!(
            is_documented,
            "unexpected UnknownConstruct not covered by any documented case: {}",
            d.message
        );
    }
    assert_eq!(
        unknown_construct.len(),
        55,
        "UnknownConstruct diagnostic count drifted from the README baseline"
    );

    let unterminated = report
        .diagnostics
        .iter()
        .filter(|d| d.kind == klew_model::DiagnosticKind::UnterminatedString)
        .count();
    assert_eq!(
        unterminated, 1,
        "RISK005's unclosed-quote case (pgm/adhoc/2024_11_20_query_status_check.sas) drifted"
    );
}
