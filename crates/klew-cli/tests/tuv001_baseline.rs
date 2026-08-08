//! TUV-001 is the realistic-study fixture — built for plausibility, not rule
//! coverage, so it does not fit `coverage.rs`'s "every rule fires" pattern,
//! and at 80 programs / 84 WORK datasets it is too large to hand-trace into
//! an exact `golden.rs` graph the way `simple_study`/`clean_study` are.
//!
//! What it needs instead is a tripwire: a human read the report once
//! (`fixtures/projects/tuv001_study/README.md` documents each finding's
//! cause) and this test freezes that read so a rule breaking, or a fixture
//! edit changing the code, is caught instead of drifting unnoticed. A count
//! changing here is not necessarily wrong — it means go re-read the report
//! and update both this test and the README together.

use std::{collections::BTreeMap, path::PathBuf};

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
        .expect("tuv001_study has no klew.toml, so this is the documented default config");

    // Mirrors `pipeline::run`: several rules (RUN001 among them) are only
    // correct once they know which folder is which, and the raw default
    // config's layout is unresolved until this runs.
    let sas_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    config.layout = klew_cli::layout::resolve(&config.layout, &sas_paths, &other);

    klew_cli::audit::run(
        &root,
        &files,
        &config,
        &klew_cli::audit::AuditOptions {
            include_snippets: false,
            now: 0,
            reviews: Default::default(),
            logs: Some(root.join("output/logs")),
            other_paths: other,
        },
    )
}

#[test]
fn baseline_finding_counts_have_not_drifted() {
    let report = audit();

    let mut by_severity: BTreeMap<Severity, usize> = BTreeMap::new();
    for finding in &report.findings {
        *by_severity.entry(finding.severity).or_default() += 1;
    }

    // README.md "Current baseline": 1 Critical, 3 High, 3 Low, verified by hand
    // this session against each finding's evidence.
    assert_eq!(
        by_severity.get(&Severity::Critical).copied().unwrap_or(0),
        1,
        "Critical count drifted from the README-documented baseline (SAFE002 \
         on the submission-package reference-copy programs)"
    );
    assert_eq!(
        by_severity.get(&Severity::High).copied().unwrap_or(0),
        3,
        "High count drifted from the README-documented baseline (DUP001 + \
         QC020 + RUN001 on the submission-package reference copies, which \
         have no log because they are never executed as part of this study)"
    );
    assert_eq!(
        by_severity.get(&Severity::Low).copied().unwrap_or(0),
        3,
        "Low count drifted from the README-documented baseline (an UnsafeMerge \
         + DEAD001 on the not-yet-called m_pct macro + DEAD004 on QC and the \
         submission-package reference copies, none of which any driver reaches)"
    );
    assert_eq!(
        by_severity.get(&Severity::Medium).copied().unwrap_or(0),
        3,
        "Medium count drifted from the README-documented baseline (RISK001 on \
         ADAM.ADAE's and SDTM.DM's fan-in, plus FMT001 on the archived $RSF \
         typo vs. the current, fixed catalog)"
    );
    // TRACE004 ("18 starting inputs to this study") is a Limitation, not a
    // Problem — Klew reporting what it could not follow, not a defect. It is
    // still one entry in `report.findings` alongside the four Problems above.
    assert_eq!(
        by_severity.get(&Severity::Info).copied().unwrap_or(0),
        1,
        "Info count drifted from the README-documented baseline (TRACE004, \
         the study's external inputs)"
    );

    let rules: BTreeMap<&str, usize> = report.findings.iter().fold(BTreeMap::new(), |mut m, f| {
        *m.entry(f.rule.as_str()).or_default() += 1;
        m
    });
    assert_eq!(
        rules.keys().copied().collect::<Vec<_>>(),
        vec![
            "DEAD001", "DEAD004", "DUP001", "FMT001", "QC020", "RISK001", "RUN001", "SAFE002",
            "SAFE011", "TRACE004"
        ],
        "the set of rules firing on tuv001_study changed — re-read the report \
         (README.md \"Documented quirks\") before updating this list"
    );
}

#[test]
fn unknown_construct_diagnostics_are_only_the_documented_gap() {
    // README.md "docs/SAS-PARSING.md overclaims KNOWN_PROCS": LIFETEST, PHREG
    // and SGPLOT are not in klew-sas's KNOWN_PROCS table, and TUV-001's
    // survival-analysis programs use all three. 16 diagnostics, verified by
    // hand this session. Any other UnknownConstruct here is a new gap, not
    // this one — investigate before touching the count.
    let report = audit();

    let unknown_construct: Vec<&klew_model::ParseDiagnostic> = report
        .diagnostics
        .iter()
        .filter(|d| d.kind == klew_model::DiagnosticKind::UnknownConstruct)
        .collect();

    for d in &unknown_construct {
        let is_documented_gap = ["PROC LIFETEST", "PROC PHREG", "PROC SGPLOT"]
            .iter()
            .any(|proc| d.message.contains(proc));
        assert!(
            is_documented_gap,
            "unexpected UnknownConstruct not covered by the README's \
             LIFETEST/PHREG/SGPLOT gap: {}",
            d.message
        );
    }
    assert_eq!(
        unknown_construct.len(),
        16,
        "UnknownConstruct diagnostic count drifted from the README baseline"
    );
}
