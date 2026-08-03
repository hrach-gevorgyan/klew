//! Comparing a run against the previous one.
//!
//! The question a lead has on the second run is "did it get better?". Without
//! an answer the report is a snapshot, and a snapshot gets opened once. This
//! turns Klew from a scan into something with a trend.

use klew_model::{AuditResult, Comparison, Finding, FindingStatus, FixedFinding};

#[derive(Debug, thiserror::Error)]
pub enum CompareError {
    #[error("the previous report could not be read: {0}")]
    Unreadable(String),
    #[error("the previous report is not valid Klew JSON: {0}")]
    Malformed(String),
    #[error(
        "the previous report uses schema {found}, this one uses {current}; \
         they cannot be compared"
    )]
    SchemaMismatch { found: String, current: String },
    #[error(
        "the previous report is for project `{found}`, this run is for `{current}`. \
         Comparing them would report one study's findings as the other's progress. \
         If this is deliberate — the study was renamed or moved — pass the report \
         from the same study instead."
    )]
    DifferentProject { found: String, current: String },
}

/// Loads a previous `audit.json`.
///
/// A schema mismatch is refused rather than attempted. Comparing findings
/// across a schema change would silently report the whole study as fixed and
/// re-broken, which is worse than declining to answer.
pub fn load_previous(text: &str, project_name: &str) -> Result<AuditResult, CompareError> {
    // A byte order mark makes serde_json fail with "expected value at line 1
    // column 1", which tells the reader nothing. Windows tooling writes them
    // constantly — PowerShell's `Set-Content -Encoding utf8` does — and a
    // Windows-first tool that chokes on its own output file is not acceptable.
    let text = text.trim_start_matches('\u{feff}');

    // The version is read before the rest is deserialized, not after. A report
    // from an incompatible schema will usually fail to deserialize at all, so
    // checking afterwards means the user gets a serde parse error instead of
    // "these cannot be compared" — technically true and useless.
    let loose: serde_json::Value =
        serde_json::from_str(text).map_err(|error| CompareError::Malformed(error.to_string()))?;

    let found = loose
        .get("schema_version")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    // Major *and* minor. Klew is 0.x, where the major number cannot carry a
    // compatibility promise: 0.1.0 and 0.2.0 share a major and do not share
    // finding keys, so a 0.1.0 report compared against 0.2.0 silently reported
    // every finding as new and one as fixed. In 0.x the minor is the breaking
    // number. Revisit at 1.0, when the major means something again.
    let series = |version: &str| {
        let mut parts = version.split('.');
        let major = parts.next().unwrap_or_default().to_string();
        let minor = parts.next().unwrap_or_default().to_string();
        if major == "0" {
            format!("{major}.{minor}")
        } else {
            major
        }
    };
    if series(&found) != series(klew_model::SCHEMA_VERSION) {
        return Err(CompareError::SchemaMismatch {
            found,
            current: klew_model::SCHEMA_VERSION.to_string(),
        });
    }

    let previous_name = loose
        .get("project")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or_default()
        .to_string();

    // Without this, comparing two studies reports one's findings as the
    // other's progress — "9 fixed" for work nobody did, with nothing to
    // suggest the numbers are meaningless.
    if !previous_name.is_empty() && previous_name != project_name {
        return Err(CompareError::DifferentProject {
            found: previous_name,
            current: project_name.to_string(),
        });
    }

    serde_json::from_value(loose).map_err(|error| CompareError::Malformed(error.to_string()))
}

/// Marks each current finding `New` or `Persisting`, and returns what is gone.
///
/// Accepted findings keep their `Accepted` status: a decision the team recorded
/// outranks "this is also new", and showing an acceptance as new would invite
/// it to be reviewed again every run.
pub fn apply(current: &mut [Finding], previous: &AuditResult) -> Comparison {
    let before: Vec<&Finding> = previous.findings.iter().collect();

    let mut new_count = 0;
    let mut persisting_count = 0;

    for finding in current.iter_mut() {
        let seen_before = before.iter().any(|old| old.key == finding.key);

        if finding.status != FindingStatus::Accepted {
            finding.status = if seen_before {
                FindingStatus::Persisting
            } else {
                FindingStatus::New
            };
        }

        if seen_before {
            persisting_count += 1;
        } else {
            new_count += 1;
        }
    }

    let live: Vec<&str> = current.iter().map(|f| f.key.as_str()).collect();
    let mut fixed: Vec<FixedFinding> = before
        .iter()
        .filter(|old| !live.contains(&old.key.as_str()))
        .map(|old| FixedFinding {
            key: old.key.clone(),
            rule: old.rule.as_str().to_string(),
            title: old.title.clone(),
            severity: old.severity,
        })
        .collect();

    // Stable order so two runs over the same inputs produce identical reports.
    fixed.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.rule.cmp(&b.rule))
            .then_with(|| a.key.cmp(&b.key))
    });
    fixed.dedup_by(|a, b| a.key == b.key);

    Comparison {
        previous_generated_at: previous.generated_at,
        previous_code_identity: previous.project.code_identity.clone(),
        fixed,
        new_count,
        persisting_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klew_model::*;

    fn finding(key: &str, rule: &'static str, severity: Severity) -> Finding {
        Finding {
            id: FindingId(0),
            rule: RuleId::new(rule),
            kind: FindingKind::Problem,
            status: FindingStatus::New,
            acceptance: None,
            key: key.to_string(),
            severity,
            category: FindingCategory::Maintainability,
            title: "t".to_string(),
            detail: "d".to_string(),
            remedy: None,
            locations: Vec::new(),
            instances: Vec::new(),
            summary: None,
            entities: Vec::new(),
            evidence: Evidence::HardcodedPath {
                path: "p".to_string(),
            },
            snippet: None,
        }
    }

    fn previous(findings: Vec<Finding>) -> AuditResult {
        AuditResult {
            schema_version: SCHEMA_VERSION.to_string(),
            klew_version: "0.1.0".to_string(),
            generated_at: 100,
            project: ProjectMeta {
                root: "s".to_string(),
                name: "s".to_string(),
                file_count: 1,
                scanned_at: 100,
                code_identity: "aaaa".to_string(),
                hash_algorithm: "fnv1a-64".to_string(),
            },
            files: Vec::new(),
            entities: Vec::new(),
            edges: Vec::new(),
            findings,
            metrics: ProjectMetrics {
                total_loc: 0,
                program_count: 0,
                macro_count: 0,
                dataset_count: 0,
                findings_by_severity: Default::default(),
                findings_by_category: Default::default(),
                open_problem_count: 0,
                accepted_count: 0,
                limitation_count: 0,
                duplication_ratio: 0.0,
                resolution_coverage: 0.0,
                permanent_dataset_count: 0,
                work_dataset_count: 0,
                step_census: Default::default(),
            },
            run_order: Default::default(),
            comparison: None,
            deliverables: Vec::new(),
            qc_coverage: Vec::new(),
            impact: Vec::new(),
            checks: Vec::new(),
            diagnostics: Vec::new(),
            config: ConfigSnapshot {
                risk_weights: Default::default(),
                thresholds: Default::default(),
                disabled_rules: Vec::new(),
                severity_overrides: Default::default(),
                rule_ignores: Default::default(),
                no_snippets: false,
            },
        }
    }

    #[test]
    fn a_finding_present_in_both_runs_is_persisting() {
        let old = previous(vec![finding("k1", "HARD001", Severity::Medium)]);
        let mut current = vec![finding("k1", "HARD001", Severity::Medium)];

        let comparison = apply(&mut current, &old);

        assert_eq!(current[0].status, FindingStatus::Persisting);
        assert_eq!(comparison.persisting_count, 1);
        assert_eq!(comparison.new_count, 0);
        assert!(comparison.fixed.is_empty());
    }

    #[test]
    fn a_finding_only_in_this_run_is_new() {
        let old = previous(Vec::new());
        let mut current = vec![finding("k1", "HARD001", Severity::Medium)];

        let comparison = apply(&mut current, &old);

        assert_eq!(current[0].status, FindingStatus::New);
        assert_eq!(comparison.new_count, 1);
    }

    #[test]
    fn a_finding_only_in_the_previous_run_is_reported_as_fixed() {
        // The reason to open the report a second time.
        let old = previous(vec![finding("gone", "DOC001", Severity::Low)]);
        let mut current = vec![finding("k1", "HARD001", Severity::Medium)];

        let comparison = apply(&mut current, &old);

        assert_eq!(comparison.fixed.len(), 1);
        assert_eq!(comparison.fixed[0].key, "gone");
        assert_eq!(comparison.fixed[0].rule, "DOC001");
    }

    #[test]
    fn an_accepted_finding_keeps_its_status_rather_than_becoming_new() {
        // A decision the team recorded outranks novelty; re-flagging it as new
        // every run would ask them to review the same waiver forever.
        let old = previous(Vec::new());
        let mut current = vec![finding("k1", "HARD001", Severity::Medium)];
        current[0].status = FindingStatus::Accepted;

        apply(&mut current, &old);

        assert_eq!(current[0].status, FindingStatus::Accepted);
    }

    #[test]
    fn fixed_findings_are_ordered_worst_first_and_deduplicated() {
        let old = previous(vec![
            finding("a", "DOC001", Severity::Low),
            finding("b", "RISK001", Severity::High),
            finding("a", "DOC001", Severity::Low),
        ]);
        let mut current: Vec<Finding> = Vec::new();

        let comparison = apply(&mut current, &old);

        assert_eq!(comparison.fixed.len(), 2, "the duplicate key collapses");
        assert_eq!(comparison.fixed[0].severity, Severity::High);
    }

    /// A previous report, as JSON, with the fields the guards look at.
    fn report_json(schema: &str, project: &str) -> String {
        format!(
            r#"{{"schema_version":"{schema}","klew_version":"0.1.0","generated_at":1,
            "project":{{"root":"a","name":"{project}","file_count":0,"scanned_at":1}},
            "files":[],"entities":[],"edges":[],"findings":[],
            "metrics":{{"total_loc":0,"program_count":0,"macro_count":0,"dataset_count":0,
            "findings_by_severity":{{}},"findings_by_category":{{}},"avg_complexity":0.0,
            "duplication_ratio":0.0,"resolution_coverage":0.0,
            "limitation_count":0}},"diagnostics":[],
            "config":{{"risk_weights":{{}},"thresholds":{{}},"disabled_rules":[],
            "severity_overrides":{{}},"rule_ignores":{{}},"no_snippets":false}}}}"#
        )
    }

    #[test]
    fn a_report_from_another_project_is_refused() {
        // Otherwise one study's findings are reported as another's progress:
        // comparing clean_study against simple_study's report claimed nine
        // findings "fixed" for work nobody did, with nothing to flag it.
        let previous = report_json(klew_model::SCHEMA_VERSION, "simple_study");
        assert!(matches!(
            load_previous(&previous, "clean_study"),
            Err(CompareError::DifferentProject { .. })
        ));
    }

    #[test]
    fn the_same_project_compares_normally() {
        let previous = report_json(klew_model::SCHEMA_VERSION, "abc001");
        assert!(load_previous(&previous, "abc001").is_ok());
    }

    #[test]
    fn an_earlier_zero_minor_is_refused_because_keys_did_not_exist() {
        // 0.1.0 and 0.2.0 share a major and do not share finding keys. Checking
        // only the major let a 0.1.0 report through, and every finding then came
        // out "new" with one "fixed" — silently, on an unchanged study.
        let previous = report_json("0.1.0", "abc001");
        assert!(matches!(
            load_previous(&previous, "abc001"),
            Err(CompareError::SchemaMismatch { .. })
        ));
    }

    #[test]
    fn a_byte_order_mark_on_the_previous_report_is_tolerated() {
        // Windows tooling writes them; `Set-Content -Encoding utf8` does. Left
        // unhandled, serde reports "expected value at line 1 column 1", which
        // tells the reader nothing about what is wrong.
        let previous = format!(
            "\u{feff}{}",
            report_json(klew_model::SCHEMA_VERSION, "abc001")
        );
        assert!(load_previous(&previous, "abc001").is_ok());
    }

    #[test]
    fn comparing_across_a_schema_major_is_refused() {
        // Rather than reporting every finding as fixed and re-broken.
        let json = r#"{"schema_version":"99.0.0","klew_version":"0.1.0","generated_at":1,
            "project":{"root":"a","name":"a","file_count":0,"scanned_at":1},
            "files":[],"entities":[],"edges":[],"findings":[],
            "metrics":{},"diagnostics":[],
            "config":{"risk_weights":{},"thresholds":{},"disabled_rules":[],
            "severity_overrides":{},"rule_ignores":{},"no_snippets":false}}"#;

        assert!(matches!(
            load_previous(json, "a"),
            Err(CompareError::SchemaMismatch { .. })
        ));
    }

    #[test]
    fn an_unparseable_previous_report_is_an_error_not_a_silent_skip() {
        assert!(load_previous("{not json", "a").is_err());
    }
}
