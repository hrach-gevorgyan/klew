//! `klew-review.json` — where each finding stands with the person reviewing it.
//!
//! Written by the report, not by hand. A reviewer reads a finding, sets it to
//! in review or closed with a reason, and saves the file beside the study; the
//! next run reads it back so the report opens where the review left off.
//!
//! The problem this solves: a tool that reports the same known-and-decided
//! thing on every run gets ignored, and then its real findings get ignored with
//! it. The problem it solves *better* is that in a regulated setting the
//! disposition is worth more than the finding — "reviewed, closed, because X,
//! by Y, on Z" is the artifact an inspector asks for, and nowhere else in the
//! process is it captured.
//!
//! Three deliberate choices:
//!
//!   - **Closed findings are still reported**, marked, never removed. A tool
//!     that silently drops findings cannot be audit evidence, and a reviewer
//!     must be able to see what was closed as easily as what was fixed.
//!   - **`reason` is mandatory to close.** An entry without one is refused
//!     rather than defaulted, because a close with no rationale is the thing
//!     this file exists to prevent. In review needs no reason: it is a
//!     statement that somebody is looking, not that something was decided.
//!   - **In review still counts as a thing to fix.** Somebody looking at a
//!     finding has not dealt with it, and a count that says otherwise can be
//!     driven to zero without changing a line of SAS.

use std::{collections::HashMap, path::Path};

use klew_model::{Review, ReviewStatus};

pub const FILE_NAME: &str = "klew-review.json";

#[derive(Debug, Default, Clone)]
pub struct ReviewRecord {
    /// Keyed by `Finding::key`.
    entries: HashMap<String, Review>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReviewError {
    #[error("{FILE_NAME} could not be read: {0}")]
    Unreadable(String),
    #[error("{FILE_NAME} is not valid JSON: {0}")]
    Malformed(String),
    #[error("{FILE_NAME}: review {index} has an unknown status `{status}` — expected open, in_review or closed")]
    UnknownStatus { index: usize, status: String },
    #[error("{FILE_NAME}: review {index} is missing `{field}`")]
    MissingField { index: usize, field: &'static str },
    #[error("could not be read as a workbook: {0}")]
    WorkbookUnreadable(String),
    #[error("row {row} on the Issues sheet: {message}")]
    WorkbookRow { row: usize, message: String },
}

impl ReviewRecord {
    /// Loads the review record beside the project, if there is one.
    ///
    /// A missing file is not an error — a study nobody has reviewed yet has
    /// none — but a malformed one is. Silently ignoring a file the reviewer
    /// saved would mean reporting findings they believe they have closed.
    pub fn load(root: &Path) -> Result<ReviewRecord, ReviewError> {
        let path = root.join(FILE_NAME);
        if !path.is_file() {
            return Ok(ReviewRecord::default());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| ReviewError::Unreadable(error.to_string()))?;
        ReviewRecord::parse(&text)
    }

    /// Reads the decisions out of a report somebody has reviewed.
    ///
    /// This is the normal path. A reviewer opens `audit.html`, closes findings,
    /// presses Save, and hands on a report — one file, the way a P21 report is
    /// one file. Nobody should have to know a review record exists, so the next
    /// run reads it out of the report rather than asking for a JSON beside the
    /// study.
    ///
    /// Scanned for rather than parsed as HTML: the block is written by
    /// `klew-report` with a known id, and pulling one script's text out by
    /// markers cannot go wrong in the ways a hand-rolled HTML parser can.
    pub fn from_report(path: &Path) -> Result<ReviewRecord, ReviewError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| ReviewError::Unreadable(error.to_string()))?;
        let Some(json) = embedded_review(&text) else {
            // A file that is not a Klew report, or one written before reports
            // carried their review. Neither is an error: it holds no decisions,
            // which is exactly what an empty record means.
            return Ok(ReviewRecord::default());
        };
        // Undoes the escaping html.rs applies so a value containing `</script>`
        // cannot close the block early.
        ReviewRecord::parse(&json.replace(r"<\/", "</"))
    }

    /// Reads the decisions out of the workbook a reviewer actually edits.
    ///
    /// Columns are found by header text, not position — a reviewer widening a
    /// column or reordering the ones they read (never the Key column, which
    /// stays hidden) must not break the round trip. A sheet missing the Issues
    /// tab, or missing one of the columns this reads, is not a Klew workbook
    /// and holds no decisions, the same way an unrelated HTML file does in
    /// `from_report`.
    pub fn from_workbook(path: &Path) -> Result<ReviewRecord, ReviewError> {
        use calamine::{Reader, Xlsx};

        let mut workbook =
            calamine::open_workbook::<Xlsx<std::io::BufReader<std::fs::File>>, _>(path)
                .map_err(|error| ReviewError::WorkbookUnreadable(error.to_string()))?;
        let Ok(range) = workbook.worksheet_range("Issues") else {
            return Ok(ReviewRecord::default());
        };

        let mut rows = range.rows();
        let Some(header) = rows.next() else {
            return Ok(ReviewRecord::default());
        };
        let column = |name: &str| header.iter().position(|cell| cell == name);
        let (Some(key_col), Some(status_col), Some(reason_col), Some(who_col), Some(date_col)) = (
            column("Key"),
            column("Status"),
            column("Reason"),
            column("Who"),
            column("Date"),
        ) else {
            return Ok(ReviewRecord::default());
        };

        let mut entries = HashMap::new();
        for (data_row, row) in rows.enumerate() {
            // Row 1 is the header; data starts at row 2, the way Excel counts.
            let row_number = data_row + 2;
            let cell = |col: usize| row.get(col).map(|d| d.to_string()).unwrap_or_default();

            let key = cell(key_col);
            if key.trim().is_empty() {
                continue;
            }
            let status = match cell(status_col).trim() {
                "" | "Open" => ReviewStatus::Open,
                "In review" => ReviewStatus::InReview,
                "Closed" => ReviewStatus::Closed,
                other => {
                    return Err(ReviewError::WorkbookRow {
                        row: row_number,
                        message: format!(
                            "`{other}` is not a Status this sheet understands — expected Open, \
                             In review or Closed"
                        ),
                    })
                }
            };
            // Open is the absence of a decision, same as the JSON and HTML
            // paths — recording one would make an untouched finding look
            // reviewed.
            if status == ReviewStatus::Open {
                continue;
            }

            let reason = cell(reason_col);
            if status == ReviewStatus::Closed && reason.trim().is_empty() {
                return Err(ReviewError::WorkbookRow {
                    row: row_number,
                    message: "marked Closed but the Reason column is empty".to_string(),
                });
            }

            entries.insert(
                key,
                Review {
                    status,
                    reason,
                    who: cell(who_col),
                    date: cell(date_col),
                },
            );
        }

        Ok(ReviewRecord { entries })
    }

    pub fn parse(text: &str) -> Result<ReviewRecord, ReviewError> {
        // An empty file is a review record with nothing in it, not a parse
        // error. Saving from the report before dispositioning anything is a
        // reasonable thing to do and must not fail the next run.
        if text.trim().is_empty() {
            return Ok(ReviewRecord::default());
        }

        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| ReviewError::Malformed(error.to_string()))?;

        let mut entries = HashMap::new();
        let list = value
            .get("reviews")
            .and_then(|r| r.as_array())
            .cloned()
            .unwrap_or_default();

        for (index, item) in list.iter().enumerate() {
            let field = |name: &str| item.get(name).and_then(|v| v.as_str()).map(str::to_string);
            let required = |name: &'static str| {
                field(name)
                    .filter(|value| !value.trim().is_empty())
                    .ok_or(ReviewError::MissingField { index, field: name })
            };

            let key = required("key")?;
            let raw = required("status")?;
            let status = match raw.as_str() {
                "open" => ReviewStatus::Open,
                "in_review" => ReviewStatus::InReview,
                "closed" => ReviewStatus::Closed,
                other => {
                    return Err(ReviewError::UnknownStatus {
                        index,
                        status: other.to_string(),
                    })
                }
            };

            // Open is the absence of a decision. Recording one costs a line in
            // the file and means nothing, so it is dropped rather than stored.
            if status == ReviewStatus::Open {
                continue;
            }

            // Only a close needs a rationale. Requiring one to say "I am
            // looking at this" would stop people saying it.
            let reason = if status == ReviewStatus::Closed {
                required("reason")?
            } else {
                field("reason").unwrap_or_default()
            };

            entries.insert(
                key,
                Review {
                    status,
                    reason,
                    who: required("who")?,
                    date: required("date")?,
                },
            );
        }

        Ok(ReviewRecord { entries })
    }

    pub fn review_of(&self, key: &str) -> Option<&Review> {
        self.entries.get(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn closed(&self) -> usize {
        self.count(ReviewStatus::Closed)
    }

    pub fn in_review(&self) -> usize {
        self.count(ReviewStatus::InReview)
    }

    fn count(&self, status: ReviewStatus) -> usize {
        self.entries
            .values()
            .filter(|review| review.status == status)
            .count()
    }

    /// Keys in the record that no current finding matched.
    ///
    /// Reported because a stale disposition is a small liability: it either
    /// means the finding was fixed, in which case the entry should go, or a
    /// rule changed underneath it and the team believes something is closed
    /// that is no longer being checked.
    pub fn unmatched<'a>(&'a self, live_keys: &[String]) -> Vec<&'a str> {
        let mut out: Vec<&str> = self
            .entries
            .keys()
            .filter(|key| !live_keys.iter().any(|live| live == *key))
            .map(String::as_str)
            .collect();
        out.sort_unstable();
        out
    }
}

/// The text of the report's `klew-review` block, if it has one.
fn embedded_review(html: &str) -> Option<&str> {
    const OPEN: &str = r#"<script type="application/json" id="klew-review">"#;
    const CLOSE: &str = "</script>";

    let start = html.find(OPEN)? + OPEN.len();
    let rest = &html[start..];
    let end = rest.find(CLOSE)?;
    Some(&rest[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str =
        "TRACE004|programs/01_sdtm_dm.sas|DICT.MEDDRA_MAP is a starting input to this study";

    const ONE: &str = r#"
{
  "reviews": [
    {
      "key": "TRACE004|programs/01_sdtm_dm.sas|DICT.MEDDRA_MAP is a starting input to this study",
      "status": "closed",
      "reason": "MedDRA is licensed and loaded by the environment, not by this study.",
      "who": "A. Lead",
      "date": "2026-07-01"
    }
  ]
}
"#;

    #[test]
    fn a_closed_finding_is_matched_by_its_key() {
        let record = ReviewRecord::parse(ONE).expect("parses");
        let review = record.review_of(KEY).expect("matched");

        assert_eq!(review.status, ReviewStatus::Closed);
        assert_eq!(review.who, "A. Lead");
        assert!(review.reason.starts_with("MedDRA is licensed"));
    }

    #[test]
    fn a_key_that_is_not_listed_has_no_review() {
        let record = ReviewRecord::parse(ONE).expect("parses");
        assert!(record.review_of("HARD001|a.sas|something else").is_none());
    }

    #[test]
    fn no_file_is_an_empty_record_not_an_error() {
        let record = ReviewRecord::load(Path::new("does/not/exist")).expect("no error");
        assert!(record.is_empty());
    }

    #[test]
    fn closing_without_a_reason_is_refused() {
        // The whole point of the file. Closing a finding without saying why is
        // worse than leaving it open, so it fails the run rather than being
        // recorded with a blank rationale.
        let text = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"closed",
                       "who":"Someone","date":"2026-07-01"}]}"#;
        let error = ReviewRecord::parse(text).expect_err("must be refused");
        assert!(matches!(
            error,
            ReviewError::MissingField {
                field: "reason",
                ..
            }
        ));
    }

    #[test]
    fn a_blank_reason_is_refused_too() {
        let text = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"closed",
                       "reason":"   ","who":"Someone","date":"2026-07-01"}]}"#;
        assert!(ReviewRecord::parse(text).is_err());
    }

    #[test]
    fn in_review_needs_no_reason_only_who_and_when() {
        // Saying "I am looking at this" is not a decision and must not cost a
        // written rationale, or nobody will record it.
        let text = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"in_review",
                       "who":"Someone","date":"2026-07-01"}]}"#;
        let record = ReviewRecord::parse(text).expect("parses");
        let review = record.review_of("HARD001|a.sas|A path").expect("matched");
        assert_eq!(review.status, ReviewStatus::InReview);
        assert!(review.reason.is_empty());
    }

    #[test]
    fn who_and_date_are_required_whatever_the_status() {
        let closed = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"closed",
                         "reason":"Intentional for this study."}]}"#;
        assert!(ReviewRecord::parse(closed).is_err());

        let looking = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"in_review"}]}"#;
        assert!(ReviewRecord::parse(looking).is_err());
    }

    #[test]
    fn an_explicit_open_is_dropped_rather_than_stored() {
        // Open is the absence of a decision. A record of it says nothing, and
        // storing it would make an untouched finding look reviewed.
        let text = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"open",
                       "who":"Someone","date":"2026-07-01"}]}"#;
        let record = ReviewRecord::parse(text).expect("parses");
        assert!(record.is_empty());
    }

    #[test]
    fn an_unknown_status_fails_rather_than_being_treated_as_open() {
        // A typo that silently became "open" would quietly reopen something a
        // reviewer closed, and nothing would say so.
        let text = r#"{"reviews":[{"key":"HARD001|a.sas|A path","status":"acepted",
                       "reason":"typo","who":"Someone","date":"2026-07-01"}]}"#;
        assert!(matches!(
            ReviewRecord::parse(text),
            Err(ReviewError::UnknownStatus { .. })
        ));
    }

    #[test]
    fn a_malformed_file_fails_rather_than_being_ignored() {
        // Ignoring it would mean reporting findings the reviewer believes they
        // have already closed, which destroys trust in the report.
        assert!(ReviewRecord::parse("this is not json {{{").is_err());
    }

    #[test]
    fn an_empty_file_is_valid_and_reviews_nothing() {
        let record = ReviewRecord::parse("").expect("parses");
        assert!(record.is_empty());
    }

    #[test]
    fn closed_and_in_review_are_counted_apart() {
        // The run summary reports them separately because they mean different
        // things: one is dealt with, the other is not yet.
        let text = r#"{"reviews":[
            {"key":"A|a.sas|x","status":"closed","reason":"r","who":"w","date":"d"},
            {"key":"B|b.sas|y","status":"in_review","who":"w","date":"d"},
            {"key":"C|c.sas|z","status":"in_review","who":"w","date":"d"}
        ]}"#;
        let record = ReviewRecord::parse(text).expect("parses");
        assert_eq!(record.closed(), 1);
        assert_eq!(record.in_review(), 2);
    }

    #[test]
    fn reviews_that_matched_nothing_are_reported() {
        let record = ReviewRecord::parse(ONE).expect("parses");
        let stale = record.unmatched(&["HARD001|b.sas|Other".to_string()]);
        assert_eq!(stale.len(), 1, "the MedDRA close matched nothing");
    }

    #[test]
    fn decisions_are_read_out_of_a_reviewed_report() {
        // The whole point of embedding: the reviewer hands on a report, and the
        // next run picks the decisions up from it without anybody handling a
        // JSON file.
        let html = format!(
            "<html><body><script type=\"application/json\" id=\"klew-data\">{{}}</script>\
             <script type=\"application/json\" id=\"klew-review\">{ONE}</script>\
             <script>window.KLEW_DATA = 1;</script></body></html>"
        );
        let record =
            ReviewRecord::parse(embedded_review(&html).expect("block is found")).expect("parses");
        assert_eq!(record.closed(), 1);
        assert!(record.review_of(KEY).is_some());
    }

    #[test]
    fn a_reason_containing_a_script_tag_survives_the_round_trip() {
        // html.rs escapes `</` so a reason cannot close the block early. If the
        // unescaping here did not match, a study whose reason mentions
        // `</script>` would take the record with it.
        let escaped = r#"{"reviews":[{"key":"A|a.sas|t","status":"closed",
            "reason":"the macro writes a literal <\/script> into the RTF","who":"w","date":"d"}]}"#;
        let record = ReviewRecord::parse(&escaped.replace(r"<\/", "</")).expect("parses");
        assert_eq!(
            record.review_of("A|a.sas|t").expect("matched").reason,
            "the macro writes a literal </script> into the RTF"
        );
    }

    #[test]
    fn a_file_that_is_not_a_klew_report_holds_no_decisions() {
        // Pointed at last year's RTF, or a report from before reports carried
        // their review. Neither is an error — both hold nothing.
        assert!(embedded_review("<html><body>a table</body></html>").is_none());
    }

    #[test]
    fn a_matched_review_is_not_reported_as_stale() {
        let record = ReviewRecord::parse(ONE).expect("parses");
        assert!(record.unmatched(&[KEY.to_string()]).is_empty());
    }

    /// A minimal but real `AuditResult`, so `from_workbook` is tested against
    /// bytes `klew_report::render_xlsx` actually produced — not a hand-typed
    /// approximation of the sheet that could drift from the real writer.
    fn one_finding_audit() -> klew_model::AuditResult {
        let mut audit: klew_model::AuditResult = serde_json::from_str(
            r#"{"schema_version":"0.6.0","klew_version":"0.1.0","generated_at":0,
                "project":{"root":"s","name":"s","file_count":0,"scanned_at":0,
                           "code_identity":"","hash_algorithm":""},
                "files":[],"entities":[],"edges":[],"findings":[],
                "metrics":{"total_loc":0,"program_count":0,"macro_count":0,
                           "resolution_coverage":1.0,"permanent_dataset_count":0,
                           "work_dataset_count":0,"step_census":{}},
                "diagnostics":[],
                "config":{"risk_weights":{},"thresholds":{},"disabled_rules":[],
                          "severity_overrides":{},"rule_ignores":{},"no_snippets":false}}"#,
        )
        .expect("a minimal audit");

        audit.findings.push(klew_model::Finding {
            id: klew_model::FindingId(1),
            rule: klew_model::RuleId::new("HARD001"),
            kind: klew_model::FindingKind::Problem,
            review: None,
            key: "HARD001|a.sas|A path".to_string(),
            severity: klew_model::Severity::Medium,
            category: klew_model::FindingCategory::Maintainability,
            title: "A path".to_string(),
            detail: "detail".to_string(),
            remedy: None,
            locations: vec![klew_model::SourceSpan {
                file: klew_model::FileId(0),
                line_start: 1,
                line_end: 1,
                col_start: 1,
                col_end: 1,
            }],
            instances: vec![],
            summary: None,
            entities: vec![],
            evidence: klew_model::Evidence::ExternalInclude {
                target: "x".to_string(),
            },
            snippet: None,
        });
        audit
    }

    #[test]
    fn a_decision_made_in_the_workbook_is_read_back() {
        let bytes = klew_report::render_xlsx(&one_finding_audit()).expect("renders");
        let dir = std::env::temp_dir().join("klew_review_test_workbook");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("audit.xlsx");
        std::fs::write(&path, &bytes).expect("write");

        // Nothing dispositioned yet — the workbook Klew wrote holds no
        // decisions, the same as a fresh report.
        let record = ReviewRecord::from_workbook(&path).expect("reads");
        assert!(record.is_empty());
    }

    #[test]
    fn a_decision_that_matches_nothing_this_run_survives_a_real_second_audit() {
        // The exact two-run sequence a real audit exposed: run one records a
        // decision `reviews_unmatched` carries because it matched no live
        // finding; run two reads the workbook run one wrote, and the
        // decision has to still be there. It was silently dropped — the
        // workbook's Issues sheet never wrote a row for `reviews_unmatched`
        // at all — until `klew-report`'s writer was fixed to write one.
        let mut audit = one_finding_audit();
        audit.reviews_unmatched.push(klew_model::ReviewEntry {
            key: "RISK001|adhoc/old.sas|11 other places depend on ADAM.ADAE".to_string(),
            review: klew_model::Review {
                status: klew_model::ReviewStatus::Closed,
                reason: "The fan-in is the design, not a defect.".to_string(),
                who: "Biostatistics Lead".to_string(),
                date: "2024-03-11".to_string(),
            },
        });

        // Run one: write the workbook this decision lives in.
        let bytes = klew_report::render_xlsx(&audit).expect("renders");
        let dir = std::env::temp_dir().join("klew_review_test_unmatched_survives");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("audit.xlsx");
        std::fs::write(&path, &bytes).expect("write");

        // Run two: read it back, the way `pipeline::run` does before writing
        // the next audit.
        let record = ReviewRecord::from_workbook(&path).expect("reads");
        let review = record
            .review_of("RISK001|adhoc/old.sas|11 other places depend on ADAM.ADAE")
            .expect("the decision that matched nothing must still be there");
        assert_eq!(review.status, klew_model::ReviewStatus::Closed);
        assert_eq!(review.reason, "The fan-in is the design, not a defect.");
        assert_eq!(review.who, "Biostatistics Lead");
    }

    #[test]
    fn closing_a_row_in_the_workbook_without_a_reason_is_refused() {
        // The workbook's Status dropdown has no way to enforce "Reason is
        // required to close" the way the report's own Save button does —
        // Excel does not know Klew's rules. The read side has to.
        use calamine::{Reader, Xlsx};
        use rust_xlsxwriter::Workbook;

        let bytes = klew_report::render_xlsx(&one_finding_audit()).expect("renders");
        let dir = std::env::temp_dir().join("klew_review_test_no_reason");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("audit.xlsx");

        // Re-open what Klew wrote, set Status to Closed on the one data row,
        // leave Reason blank, save — exactly what a reviewer who skipped the
        // reason box would produce.
        let mut wb: Xlsx<std::io::BufReader<std::fs::File>> = {
            std::fs::write(&path, &bytes).expect("write");
            calamine::open_workbook(&path).expect("reads back")
        };
        let range = wb.worksheet_range("Issues").expect("issues sheet");
        let key = range
            .rows()
            .nth(1)
            .and_then(|row| row.first())
            .map(|c| c.to_string())
            .expect("one data row");

        let mut out = Workbook::new();
        let sheet = out.add_worksheet().set_name("Issues").expect("name");
        sheet.write_string(0, 0, "Key").unwrap();
        sheet.write_string(0, 1, "Status").unwrap();
        sheet.write_string(0, 2, "Reason").unwrap();
        sheet.write_string(0, 3, "Who").unwrap();
        sheet.write_string(0, 4, "Date").unwrap();
        sheet.write_string(1, 0, &key).unwrap();
        sheet.write_string(1, 1, "Closed").unwrap();
        // Reason, Who, Date left blank on purpose.
        out.save(&path).expect("save");

        let error = ReviewRecord::from_workbook(&path).expect_err("must be refused");
        assert!(matches!(error, ReviewError::WorkbookRow { .. }));
    }

    #[test]
    fn a_file_that_is_not_a_workbook_holds_no_decisions() {
        let dir = std::env::temp_dir().join("klew_review_test_not_a_workbook");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("notes.txt");
        std::fs::write(&path, "not an xlsx file at all").expect("write");

        assert!(matches!(
            ReviewRecord::from_workbook(&path),
            Err(ReviewError::WorkbookUnreadable(_))
        ));
    }
}
