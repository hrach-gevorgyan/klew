//! The reviewer's decisions, held while the window is open.
//!
//! Separate from the window because everything here is testable without one,
//! and because the rules about what a decision needs are the product rather
//! than the interface: a close without a reason is refused here, so no screen
//! can produce a file the next run would reject.

use std::collections::BTreeMap;

use klew_model::{AuditResult, Review, ReviewStatus};

/// Decisions by key. Occurrence keys and finding keys live in the same map;
/// they never collide, because an occurrence key carries what distinguishes
/// the occurrence and a finding key carries the title.
#[derive(Debug, Default, Clone)]
pub struct Decisions {
    held: BTreeMap<String, Review>,
    /// What the report was opened holding, so the window can say what has
    /// changed since and refuse to lose it silently.
    saved: BTreeMap<String, Review>,
}

/// Why a decision was refused. Both are the reviewer's to fix, not errors.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    NoName,
    NoReason,
}

impl Decisions {
    /// Everything the run carried in: the record from a previous report, plus
    /// decisions about findings this run did not produce.
    pub fn from_audit(audit: &AuditResult) -> Decisions {
        let mut held = BTreeMap::new();
        for finding in &audit.findings {
            if let Some(review) = &finding.review {
                held.insert(finding.key.clone(), review.clone());
            }
            for instance in &finding.instances {
                if let Some(review) = &instance.review {
                    held.insert(instance.key.clone(), review.clone());
                }
            }
        }
        // Decisions whose finding did not fire this time. Kept so that saving
        // cannot delete them — a rule switched off for one run must not erase
        // what a team decided about it.
        for entry in &audit.reviews_unmatched {
            held.insert(entry.key.clone(), entry.review.clone());
        }

        Decisions {
            saved: held.clone(),
            held,
        }
    }

    pub fn status(&self, key: &str) -> ReviewStatus {
        self.held
            .get(key)
            .map_or(ReviewStatus::Open, |review| review.status)
    }

    pub fn get(&self, key: &str) -> Option<&Review> {
        self.held.get(key)
    }

    /// Records a decision, or says why it cannot.
    ///
    /// Closing needs a reason — it is the part an inspector reads, and the run
    /// refuses a close without one, so the window must not be able to write a
    /// file that will not load. In review needs only a name: requiring a
    /// written justification to say "I am looking at this" is how you get
    /// nobody saying it.
    pub fn set(
        &mut self,
        key: &str,
        status: ReviewStatus,
        who: &str,
        reason: &str,
        today: &str,
    ) -> Result<(), Refused> {
        if status == ReviewStatus::Open {
            self.held.remove(key);
            return Ok(());
        }
        if who.trim().is_empty() {
            return Err(Refused::NoName);
        }
        if status == ReviewStatus::Closed && reason.trim().is_empty() {
            return Err(Refused::NoReason);
        }

        self.held.insert(
            key.to_string(),
            Review {
                status,
                reason: reason.trim().to_string(),
                who: who.trim().to_string(),
                date: today.to_string(),
            },
        );
        Ok(())
    }

    /// Decisions made since the report was opened, and not yet written to one.
    pub fn unsaved(&self) -> usize {
        let mut count = 0;
        for (key, review) in &self.held {
            if self.saved.get(key) != Some(review) {
                count += 1;
            }
        }
        for key in self.saved.keys() {
            if !self.held.contains_key(key) {
                count += 1;
            }
        }
        count
    }

    /// Called once the decisions are in a file on disk.
    pub fn now_saved(&mut self) {
        self.saved = self.held.clone();
    }

    pub fn counts(&self) -> (usize, usize) {
        let count = |wanted: ReviewStatus| {
            self.held
                .values()
                .filter(|review| review.status == wanted)
                .count()
        };
        (count(ReviewStatus::InReview), count(ReviewStatus::Closed))
    }

    /// Puts the decisions back onto the audit, so the report is written with
    /// them inside it.
    pub fn apply(&self, audit: &mut AuditResult) {
        for finding in &mut audit.findings {
            finding.review = self.held.get(&finding.key).cloned();
            for instance in &mut finding.instances {
                instance.review = self.held.get(&instance.key).cloned();
            }
        }

        // Anything decided about a finding this run did not produce travels in
        // `reviews_unmatched`, or writing the report would drop it.
        let mut matched: Vec<&str> = Vec::new();
        for finding in &audit.findings {
            matched.push(&finding.key);
            for instance in &finding.instances {
                matched.push(&instance.key);
            }
        }
        audit.reviews_unmatched = self
            .held
            .iter()
            .filter(|(key, _)| !matched.iter().any(|live| live == key))
            .map(|(key, review)| klew_model::ReviewEntry {
                key: key.clone(),
                review: review.clone(),
            })
            .collect();
    }
}

/// Today, as the record writes it. ISO because it sorts and because nobody
/// misreads it as a different date.
pub fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0);
    from_unix(seconds)
}

/// Civil date from a unix timestamp, UTC.
///
/// Arithmetic rather than a date crate: this is the only date the application
/// needs, and a dependency for it would be a constraint question (C2) for four
/// lines of algebra. Days-from-civil, inverted — Howard Hinnant's, which is
/// the one every implementation of this uses.
pub fn from_unix(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(status: ReviewStatus, who: &str, reason: &str) -> Review {
        Review {
            status,
            reason: reason.to_string(),
            who: who.to_string(),
            date: "2026-08-06".to_string(),
        }
    }

    #[test]
    fn closing_without_a_reason_is_refused() {
        // The rule the run enforces. If the window could write a close with no
        // reason, the next run would refuse to load the file it wrote.
        let mut decisions = Decisions::default();
        let refused = decisions.set(
            "A|a.sas|x",
            ReviewStatus::Closed,
            "A. Lead",
            "  ",
            "2026-08-06",
        );
        assert_eq!(refused, Err(Refused::NoReason));
        assert_eq!(decisions.status("A|a.sas|x"), ReviewStatus::Open);
    }

    #[test]
    fn a_disposition_without_a_name_is_refused() {
        let mut decisions = Decisions::default();
        assert_eq!(
            decisions.set("A|a.sas|x", ReviewStatus::InReview, " ", "", "2026-08-06"),
            Err(Refused::NoName)
        );
    }

    #[test]
    fn in_review_needs_no_reason() {
        // Saying "I am looking at this" must not cost a written justification,
        // or nobody records it.
        let mut decisions = Decisions::default();
        decisions
            .set(
                "A|a.sas|x",
                ReviewStatus::InReview,
                "A. Lead",
                "",
                "2026-08-06",
            )
            .expect("allowed");
        assert_eq!(decisions.status("A|a.sas|x"), ReviewStatus::InReview);
    }

    #[test]
    fn setting_one_occurrence_leaves_the_others_alone() {
        // The complaint that started this: closing one duplicated block closed
        // all nine.
        let mut decisions = Decisions::default();
        decisions
            .set(
                "DUP001|a.sas|a.sas:16",
                ReviewStatus::Closed,
                "A. Lead",
                "reviewed",
                "2026-08-06",
            )
            .expect("allowed");

        assert_eq!(
            decisions.status("DUP001|a.sas|a.sas:16"),
            ReviewStatus::Closed
        );
        assert_eq!(
            decisions.status("DUP001|b.sas|b.sas:20"),
            ReviewStatus::Open
        );
    }

    #[test]
    fn open_removes_the_decision_rather_than_recording_one() {
        // Open is the absence of a decision. Storing one would make an
        // untouched finding look reviewed in the saved file.
        let mut decisions = Decisions::default();
        decisions
            .set(
                "A|a.sas|x",
                ReviewStatus::Closed,
                "A. Lead",
                "done",
                "2026-08-06",
            )
            .expect("allowed");
        decisions
            .set("A|a.sas|x", ReviewStatus::Open, "", "", "2026-08-06")
            .expect("allowed");
        assert!(decisions.get("A|a.sas|x").is_none());
    }

    #[test]
    fn unsaved_counts_what_changed_since_the_report_was_opened() {
        let mut decisions = Decisions {
            saved: BTreeMap::from([(
                "A|a.sas|x".to_string(),
                some(ReviewStatus::Closed, "L", "r"),
            )]),
            held: BTreeMap::from([(
                "A|a.sas|x".to_string(),
                some(ReviewStatus::Closed, "L", "r"),
            )]),
        };
        assert_eq!(decisions.unsaved(), 0, "nothing has been touched yet");

        decisions
            .set("B|b.sas|y", ReviewStatus::InReview, "L", "", "2026-08-06")
            .expect("allowed");
        assert_eq!(decisions.unsaved(), 1);

        // Reopening something that was closed on disk is also a change.
        decisions
            .set("A|a.sas|x", ReviewStatus::Open, "", "", "2026-08-06")
            .expect("allowed");
        assert_eq!(decisions.unsaved(), 2);

        decisions.now_saved();
        assert_eq!(decisions.unsaved(), 0);
    }

    #[test]
    fn dates_are_the_calendar_dates_they_should_be() {
        // Every one of these is a date somebody can check by hand, which is
        // the only way to test arithmetic nobody wants to re-derive.
        assert_eq!(from_unix(0), "1970-01-01");
        assert_eq!(
            from_unix(86_399),
            "1970-01-01",
            "the last second of the day"
        );
        assert_eq!(from_unix(86_400), "1970-01-02");
        // 2000 was a leap year; 1900 was not, which is where naive code breaks.
        assert_eq!(from_unix(951_782_400), "2000-02-29");
        assert_eq!(from_unix(1_770_000_000), "2026-02-02");
    }
}
