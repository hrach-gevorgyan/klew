//! Properties that hold for every rule, checked across every fixture project.
//!
//! These are the ones that are easy to break one rule at a time and hard to
//! notice: a finding with no location, text that changes between runs, a rule
//! that ignores its configuration.

mod common;

use common::{findings, findings_with, load, only};
use klew_findings::Thresholds;
use klew_model::Severity;

/// `abc001_study` is the realistic-scale fixture (D020). The others are small
/// and targeted; every invariant here must hold at both scales, because the
/// ones that break at size are the ones that matter on a real study.
const PROJECTS: &[&str] = &[
    "simple_study",
    "clean_study",
    "messy_study",
    "broken_study",
    "abc001_study",
];

#[test]
fn no_finding_is_ever_produced_without_a_location() {
    // CONSTRAINTS.md C5. A finding a reviewer cannot open is not evidence.
    for name in PROJECTS {
        let project = load(name);
        for finding in findings(&project) {
            assert!(
                !finding.locations.is_empty(),
                "{name}: {} produced a finding with no span: {}",
                finding.rule.as_str(),
                finding.title
            );
            for span in &finding.locations {
                assert!(
                    span.line_start >= 1,
                    "{name}: {} has a zero line number",
                    finding.rule.as_str()
                );
            }
        }
    }
}

#[test]
fn every_finding_has_a_title_and_a_detail() {
    for name in PROJECTS {
        let project = load(name);
        for finding in findings(&project) {
            assert!(
                !finding.title.trim().is_empty(),
                "{name}: {} has no title",
                finding.rule.as_str()
            );
            assert!(
                finding.detail.trim().len() > 20,
                "{name}: {} detail is too thin to act on: {:?}",
                finding.rule.as_str(),
                finding.detail
            );
        }
    }
}

#[test]
fn the_same_project_always_produces_the_same_findings() {
    // Determinism is what lets a report be diffed between runs, and what makes
    // "template over structured evidence" more than an intention.
    for name in PROJECTS {
        let first = findings(&load(name));
        let second = findings(&load(name));

        assert_eq!(first.len(), second.len(), "{name}: finding count changed");
        for (a, b) in first.iter().zip(&second) {
            assert_eq!(a.rule, b.rule, "{name}: rule order changed");
            assert_eq!(a.detail, b.detail, "{name}: detail text changed");
            assert_eq!(a.id, b.id, "{name}: ids changed");
        }
    }
}

#[test]
fn findings_are_ordered_most_severe_first() {
    // The real contract is problems before limitations (D013), then severity
    // within each. Asserting pure severity order across the whole list passed
    // only because every limitation on this fixture happens to be Info — a
    // single Medium limitation would have broken the test for doing exactly
    // what the sort is supposed to do.
    for name in PROJECTS {
        let project = load(name);
        let found = findings(&project);

        let seen_limitation = found
            .iter()
            .position(|f| f.kind == klew_model::FindingKind::Limitation);
        if let Some(first) = seen_limitation {
            assert!(
                found[first..]
                    .iter()
                    .all(|f| f.kind == klew_model::FindingKind::Limitation),
                "{name}: a problem appears after a limitation"
            );
        }

        for group in [
            klew_model::FindingKind::Problem,
            klew_model::FindingKind::Limitation,
        ] {
            let severities: Vec<Severity> = found
                .iter()
                .filter(|f| f.kind == group)
                .map(|f| f.severity)
                .collect();
            let mut sorted = severities.clone();
            sorted.sort_by(|a, b| b.cmp(a));
            assert_eq!(
                severities, sorted,
                "{name}: within {group:?}, a reader should meet the worst first"
            );
        }
    }
}

#[test]
fn a_disabled_rule_produces_nothing() {
    let project = load("messy_study");

    let all = findings(&project);
    assert!(!only(&all, "TRACE001").is_empty(), "TRACE001 fires here");

    let without = findings_with(
        &project,
        Thresholds::default(),
        vec!["TRACE001".to_string()],
    );
    assert!(only(&without, "TRACE001").is_empty());
    assert!(!without.is_empty(), "only that rule was turned off");
}

#[test]
fn thresholds_come_from_configuration() {
    let project = load("messy_study");

    let strict = Thresholds(
        [("RISK001.fan_in_threshold".to_string(), 2.0)]
            .into_iter()
            .collect(),
    );
    let lenient = Thresholds(
        [("RISK001.fan_in_threshold".to_string(), 500.0)]
            .into_iter()
            .collect(),
    );

    let many = only(&findings_with(&project, strict, Vec::new()), "RISK001");
    let none = only(&findings_with(&project, lenient, Vec::new()), "RISK001");

    assert!(
        !many.is_empty(),
        "a low threshold finds single points of failure"
    );
    assert!(none.is_empty(), "a high one finds none");
}

#[test]
fn every_shipped_rule_has_a_distinct_id_and_a_category() {
    let rules = klew_findings::all_rules();
    let mut ids: Vec<String> = rules.iter().map(|r| r.id().as_str().to_string()).collect();
    ids.sort();
    let unique: Vec<String> = {
        let mut copy = ids.clone();
        copy.dedup();
        copy
    };
    assert_eq!(ids, unique, "rule ids are permanent and must not collide");

    // Read the catalog rather than hardcode a count. The assertion claimed to
    // check that every documented rule is registered and actually checked a
    // number, so adding a rule meant bumping a literal and the two could drift
    // in either direction without anything noticing.
    let catalog = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/RULES-CATALOG.md"),
    )
    .expect("read RULES-CATALOG.md");

    let mut documented: Vec<String> = catalog
        .lines()
        .filter_map(|line| line.strip_prefix("### "))
        .filter_map(|heading| heading.split_whitespace().next())
        .filter(|id| {
            id.len() >= 5
                && id
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
        .map(str::to_string)
        .collect();
    documented.sort();

    assert!(
        !documented.is_empty(),
        "no rule headings found — the catalog format changed and this test is now vacuous"
    );
    assert_eq!(
        ids, documented,
        "the registry and RULES-CATALOG.md must list exactly the same rules"
    );

    // Names and severities too. The catalogue once called LOG001 Critical and
    // then explained why it was High and not Critical.
    for rule in &rules {
        let id = rule.id();
        let mut lines = catalog
            .lines()
            .skip_while(|line| !line.starts_with(&format!("### {} ", id.as_str())));
        assert_eq!(
            lines.next().unwrap_or_default(),
            format!("### {} — {}", id.as_str(), rule.name()),
            "the catalogue must use the name the report shows"
        );
        let severity = lines.next().unwrap_or_default();
        assert!(
            severity.starts_with(&format!("**{:?}", rule.default_severity())),
            "{}: the catalogue says `{severity}` and the code says {:?}",
            id.as_str(),
            rule.default_severity()
        );
        let limit = severity.contains("*limit.*");
        assert_eq!(
            limit,
            rule.kind() == klew_model::FindingKind::Limitation,
            "{}: marked as a limit in one place and not the other",
            id.as_str()
        );
    }
}

#[test]
fn aggregation_does_not_collapse_two_findings_into_one_key() {
    // R2 in the rebuild spec asked for de-duplication on `key`. There was
    // nothing to de-duplicate — 59 findings, 59 distinct keys — and the pair
    // it pointed at was two real hardcoded paths in two different files, which
    // must both be fixed and must not be merged.
    //
    // What aggregation *could* break is the opposite: a merged card takes the
    // first occurrence's title, so two cards of one rule in one file with the
    // same title would collide and one would silently disappear from the
    // baseline and from `--compare`.
    for name in PROJECTS {
        let project = load(name);
        let found = findings(&project);

        let mut keys: Vec<String> = found
            .iter()
            .map(|f| {
                let path = f
                    .locations
                    .first()
                    .and_then(|s| project.paths.get(s.file.0 as usize))
                    .cloned()
                    .unwrap_or_default();
                klew_model::Finding::key(f.rule.as_str(), &path, &f.title)
            })
            .collect();

        let before = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(
            before,
            keys.len(),
            "{name}: two findings share a key, so one would vanish from the baseline"
        );
    }
}

#[test]
fn an_aggregated_card_accounts_for_every_occurrence() {
    // A card that says "7 hardcoded paths" and carries five rows has lost two,
    // which is the silent-omission failure in a new place.
    for name in PROJECTS {
        let project = load(name);
        for finding in findings(&project) {
            if finding.instances.is_empty() {
                continue;
            }
            assert_eq!(
                finding.instances.len(),
                finding.locations.len(),
                "{name}: {} has {} instances but {} locations",
                finding.rule.as_str(),
                finding.instances.len(),
                finding.locations.len()
            );
        }
    }
}
