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
}
