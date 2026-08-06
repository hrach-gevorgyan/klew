//! What the findings list shows, and in what order.
//!
//! One row per *occurrence*, not per finding: a finding aggregating nine
//! duplicated blocks is nine pieces of work in nine files, and they are closed
//! by different people on different days. This is the same shape the HTML
//! report uses, so the two cannot tell a reader different things.

use klew_model::{AuditResult, FindingKind, ReviewStatus, Severity, SourceSpan};

use crate::review::Decisions;

pub struct Row {
    /// Identity for the review record.
    pub key: String,
    pub rule: String,
    /// The check's name, in the words the report uses.
    pub check: String,
    pub severity: Severity,
    /// `programs/adam/54_adlb.sas:118`, or empty where the finding is about a
    /// file rather than a line.
    pub where_it_is: String,
    pub at: Option<SourceSpan>,
    pub title: String,
    pub detail: String,
    pub remedy: String,
    /// True for the things Klew could not follow. They are not defects, and
    /// they are never counted as work.
    pub limitation: bool,
}

impl Row {
    pub fn status(&self, decisions: &Decisions) -> ReviewStatus {
        decisions.status(&self.key)
    }
}

/// Every occurrence in the report, worst first.
pub fn build(audit: &AuditResult) -> Vec<Row> {
    let path_of = |span: &SourceSpan| -> String {
        audit
            .files
            .iter()
            .find(|file| file.id == span.file)
            .map(|file| format!("{}:{}", file.path, span.line_start))
            .unwrap_or_default()
    };

    let check_name = |rule: &str| -> String {
        audit
            .checks
            .iter()
            .find(|check| check.rule.as_str() == rule)
            .map(|check| check.name.clone())
            .unwrap_or_else(|| rule.to_string())
    };

    let mut rows = Vec::new();
    for finding in &audit.findings {
        let limitation = finding.kind == FindingKind::Limitation;
        let check = check_name(finding.rule.as_str());
        let remedy = finding.remedy.clone().unwrap_or_default();

        if finding.instances.is_empty() {
            let at = finding.locations.first().copied();
            rows.push(Row {
                key: finding.key.clone(),
                rule: finding.rule.as_str().to_string(),
                check: check.clone(),
                severity: finding.severity,
                where_it_is: at.as_ref().map(path_of).unwrap_or_default(),
                at,
                title: finding.title.clone(),
                detail: finding.detail.clone(),
                remedy: remedy.clone(),
                limitation,
            });
            continue;
        }

        for instance in &finding.instances {
            rows.push(Row {
                key: instance.key.clone(),
                rule: finding.rule.as_str().to_string(),
                check: check.clone(),
                severity: finding.severity,
                where_it_is: path_of(&instance.at),
                at: Some(instance.at),
                // The occurrence's own label is what tells it from its
                // siblings; the finding's title is the same on all nine.
                title: if instance.label.trim().is_empty() {
                    finding.title.clone()
                } else {
                    instance.label.clone()
                },
                detail: finding.detail.clone(),
                remedy: remedy.clone(),
                limitation,
            });
        }
    }

    // Worst first, then by check so occurrences of one thing sit together,
    // then by where they are so the order is stable between runs.
    rows.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.check.cmp(&b.check))
            .then_with(|| a.where_it_is.cmp(&b.where_it_is))
    });
    rows
}

/// What the list is filtered to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    /// Everything still to do: open and in review, defects only.
    #[default]
    ToFix,
    Open,
    InReview,
    Closed,
    /// Including the limitations and the closed — the whole report.
    Everything,
}

impl Showing {
    pub fn label(self) -> &'static str {
        match self {
            Showing::ToFix => "Still to fix",
            Showing::Open => "Open only",
            Showing::InReview => "In review only",
            Showing::Closed => "Closed only",
            Showing::Everything => "Everything, including what Klew could not follow",
        }
    }

    pub fn all() -> [Showing; 5] {
        [
            Showing::ToFix,
            Showing::Open,
            Showing::InReview,
            Showing::Closed,
            Showing::Everything,
        ]
    }

    pub fn keeps(self, row: &Row, decisions: &Decisions) -> bool {
        let status = row.status(decisions);
        match self {
            Showing::Everything => true,
            // A limitation is not work. It is in the report and it is never in
            // the list of things to do, or the count means nothing.
            Showing::ToFix => !row.limitation && status != ReviewStatus::Closed,
            Showing::Open => !row.limitation && status == ReviewStatus::Open,
            Showing::InReview => status == ReviewStatus::InReview,
            Showing::Closed => status == ReviewStatus::Closed,
        }
    }
}

pub fn severity_word(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "Critical",
        Severity::High => "High",
        Severity::Medium => "Medium",
        Severity::Low => "Low",
        _ => "Worth a look",
    }
}

pub fn status_word(status: ReviewStatus) -> &'static str {
    match status {
        ReviewStatus::InReview => "In review",
        ReviewStatus::Closed => "Closed",
        _ => "Open",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klew_model::*;

    fn audit_with(findings: Vec<Finding>) -> AuditResult {
        let mut audit = empty_audit();
        audit.files = vec![FileEntry {
            id: FileId(0),
            path: "programs/a.sas".to_string(),
            content_hash: String::new(),
            source: None,
        }];
        audit.findings = findings;
        audit
    }

    fn empty_audit() -> AuditResult {
        serde_json::from_str(
            r#"{
                "schema_version": "0.6.0", "klew_version": "0.1.0", "generated_at": 0,
                "project": { "root": "s", "name": "s", "file_count": 0, "scanned_at": 0,
                             "code_identity": "", "hash_algorithm": "" },
                "files": [], "entities": [], "edges": [], "findings": [],
                "metrics": { "total_loc": 0, "program_count": 0, "macro_count": 0,
                              "resolution_coverage": 1.0, "permanent_dataset_count": 0,
                              "work_dataset_count": 0, "step_census": {} },
                "diagnostics": [],
                "config": { "risk_weights": {}, "thresholds": {}, "disabled_rules": [],
                            "severity_overrides": {}, "rule_ignores": {}, "no_snippets": false }
            }"#,
        )
        .expect("a minimal audit")
    }

    fn span() -> SourceSpan {
        SourceSpan {
            file: FileId(0),
            line_start: 12,
            line_end: 12,
            col_start: 1,
            col_end: 2,
        }
    }

    fn finding(rule: &'static str, instances: Vec<(&str, &str)>) -> Finding {
        Finding {
            id: FindingId(1),
            rule: RuleId::new(rule),
            kind: FindingKind::Problem,
            review: None,
            key: format!("{rule}|programs/a.sas|a title"),
            severity: Severity::High,
            category: FindingCategory::Risk,
            title: "a title".to_string(),
            detail: "what it means".to_string(),
            remedy: None,
            locations: vec![span()],
            instances: instances
                .into_iter()
                .map(|(key, label)| FindingInstance {
                    at: span(),
                    label: label.to_string(),
                    key: key.to_string(),
                    review: None,
                })
                .collect(),
            summary: None,
            entities: Vec::new(),
            evidence: Evidence::HardcodedPath {
                path: "C:/x".to_string(),
            },
            snippet: None,
        }
    }

    #[test]
    fn every_occurrence_gets_a_row() {
        // Nine duplicated blocks are nine rows, because they are nine pieces
        // of work — not one row that hides eight of them.
        let audit = audit_with(vec![finding(
            "DUP001",
            vec![("k1", "a.sas:16"), ("k2", "b.sas:20"), ("k3", "c.sas:31")],
        )]);
        let rows = build(&audit);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0].title, "a.sas:16",
            "the row is named by its own label"
        );
    }

    #[test]
    fn a_finding_with_no_occurrences_is_one_row() {
        let audit = audit_with(vec![finding("SAFE010", Vec::new())]);
        let rows = build(&audit);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].key, "SAFE010|programs/a.sas|a title");
        assert_eq!(rows[0].where_it_is, "programs/a.sas:12");
    }

    #[test]
    fn the_worst_is_first() {
        let mut low = finding("DOC001", Vec::new());
        low.severity = Severity::Low;
        low.key = "DOC001|programs/a.sas|a title".to_string();
        let mut critical = finding("LOG001", Vec::new());
        critical.severity = Severity::Critical;
        critical.key = "LOG001|programs/a.sas|a title".to_string();

        let rows = build(&audit_with(vec![low, critical]));
        assert_eq!(rows[0].rule, "LOG001");
        assert_eq!(rows[1].rule, "DOC001");
    }

    #[test]
    fn still_to_fix_drops_the_closed_and_the_limitations() {
        let mut audit = audit_with(vec![finding("SAFE010", Vec::new())]);
        let mut cannot_follow = finding("TRACE001", Vec::new());
        cannot_follow.kind = FindingKind::Limitation;
        cannot_follow.key = "TRACE001|programs/a.sas|a title".to_string();
        audit.findings.push(cannot_follow);

        let rows = build(&audit);
        let mut decisions = Decisions::default();
        let showing = Showing::ToFix;

        // Both are open; only the defect is work.
        let kept: Vec<&str> = rows
            .iter()
            .filter(|row| showing.keeps(row, &decisions))
            .map(|row| row.rule.as_str())
            .collect();
        assert_eq!(kept, vec!["SAFE010"]);

        // Closing it empties the list, which is the point of the filter.
        decisions
            .set(
                "SAFE010|programs/a.sas|a title",
                ReviewStatus::Closed,
                "A. Lead",
                "reviewed",
                "2026-08-06",
            )
            .expect("allowed");
        assert!(rows.iter().all(|row| !showing.keeps(row, &decisions)));
    }
}
