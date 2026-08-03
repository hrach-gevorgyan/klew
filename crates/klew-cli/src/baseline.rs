//! `klew-baseline.toml` — findings the team has reviewed and accepted.
//!
//! The problem this solves: a tool that reports the same known-and-accepted
//! thing on every run gets ignored, and then its real findings get ignored
//! with it. The problem it solves *better* is that in a regulated setting the
//! decision is worth more than the finding — "reviewed, accepted, because X,
//! by Y, on Z" is the artifact an inspector asks for, and nowhere else in the
//! process is it captured.
//!
//! Two deliberate choices:
//!
//!   - **Accepted findings are still reported**, marked, never removed. A tool
//!     that silently drops findings cannot be audit evidence, and a reviewer
//!     must be able to see what was waived as easily as what was fixed.
//!   - **`reason` is mandatory.** An entry without one is refused rather than
//!     defaulted, because an acceptance with no rationale is the thing this
//!     file exists to prevent.

use std::{collections::HashMap, path::Path};

use klew_model::Acceptance;

pub const FILE_NAME: &str = "klew-baseline.toml";

#[derive(Debug, Default, Clone)]
pub struct Baseline {
    /// Keyed by `Finding::key`.
    entries: HashMap<String, Acceptance>,
}

#[derive(Debug, thiserror::Error)]
pub enum BaselineError {
    #[error("{FILE_NAME} could not be read: {0}")]
    Unreadable(String),
    #[error("{FILE_NAME} is not valid TOML: {0}")]
    Malformed(String),
    #[error("{FILE_NAME}: accepted finding {index} is missing `{field}`")]
    MissingField { index: usize, field: &'static str },
}

impl Baseline {
    /// Loads the baseline beside the project, if there is one.
    ///
    /// A missing file is not an error — most studies will not have one — but a
    /// malformed one is. Silently ignoring a baseline the user wrote would
    /// mean reporting findings they believe they have accepted.
    pub fn load(root: &Path) -> Result<Baseline, BaselineError> {
        let path = root.join(FILE_NAME);
        if !path.is_file() {
            return Ok(Baseline::default());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| BaselineError::Unreadable(error.to_string()))?;
        Baseline::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Baseline, BaselineError> {
        let value: toml::Value =
            toml::from_str(text).map_err(|error| BaselineError::Malformed(error.to_string()))?;

        let mut entries = HashMap::new();
        let list = value
            .get("accepted")
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_default();

        for (index, item) in list.iter().enumerate() {
            let field = |name: &str| item.get(name).and_then(|v| v.as_str()).map(str::to_string);

            let key = field("key").ok_or(BaselineError::MissingField {
                index,
                field: "key",
            })?;
            let reason = field("reason").ok_or(BaselineError::MissingField {
                index,
                field: "reason",
            })?;
            if reason.trim().is_empty() {
                return Err(BaselineError::MissingField {
                    index,
                    field: "reason",
                });
            }
            let who = field("who").ok_or(BaselineError::MissingField {
                index,
                field: "who",
            })?;
            let date = field("date").ok_or(BaselineError::MissingField {
                index,
                field: "date",
            })?;

            entries.insert(key, Acceptance { reason, who, date });
        }

        Ok(Baseline { entries })
    }

    pub fn acceptance_of(&self, key: &str) -> Option<&Acceptance> {
        self.entries.get(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Keys in the baseline that no current finding matched.
    ///
    /// Reported because a stale acceptance is a small liability: it either
    /// means the finding was fixed, in which case the waiver should go, or a
    /// rule changed underneath it and the team believes something is accepted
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

/// A ready-to-paste baseline entry for a finding, so accepting one does not
/// mean hand-writing TOML and getting the key subtly wrong.
pub fn entry_template(key: &str) -> String {
    format!(
        "[[accepted]]\n\
         key    = \"{key}\"\n\
         reason = \"\"   # required — why this is acceptable for this study\n\
         who    = \"\"   # required\n\
         date   = \"\"   # required\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"
[[accepted]]
key    = "TRACE004|programs/01_sdtm_dm.sas|DICT.MEDDRA_MAP is a starting input to this study"
reason = "MedDRA is licensed and loaded by the environment, not by this study."
who    = "A. Lead"
date   = "2026-07-01"
"#;

    #[test]
    fn an_accepted_finding_is_matched_by_its_key() {
        let baseline = Baseline::parse(ONE).expect("parses");
        let acceptance = baseline
            .acceptance_of(
                "TRACE004|programs/01_sdtm_dm.sas|DICT.MEDDRA_MAP is a starting input to this study",
            )
            .expect("matched");

        assert_eq!(acceptance.who, "A. Lead");
        assert!(acceptance.reason.starts_with("MedDRA is licensed"));
    }

    #[test]
    fn a_key_that_is_not_listed_is_not_accepted() {
        let baseline = Baseline::parse(ONE).expect("parses");
        assert!(baseline
            .acceptance_of("HARD001|a.sas|something else")
            .is_none());
    }

    #[test]
    fn no_file_is_an_empty_baseline_not_an_error() {
        let baseline = Baseline::load(Path::new("does/not/exist")).expect("no error");
        assert!(baseline.is_empty());
    }

    #[test]
    fn an_acceptance_without_a_reason_is_refused() {
        // The whole point of the file. An entry that waives a finding without
        // saying why is worse than no entry at all, so it fails the run rather
        // than being accepted with a blank rationale.
        let text = r#"
[[accepted]]
key  = "HARD001|a.sas|A path"
who  = "Someone"
date = "2026-07-01"
"#;
        let error = Baseline::parse(text).expect_err("must be refused");
        assert!(matches!(
            error,
            BaselineError::MissingField {
                field: "reason",
                ..
            }
        ));
    }

    #[test]
    fn a_blank_reason_is_refused_too() {
        let text = r#"
[[accepted]]
key    = "HARD001|a.sas|A path"
reason = "   "
who    = "Someone"
date   = "2026-07-01"
"#;
        assert!(Baseline::parse(text).is_err());
    }

    #[test]
    fn who_and_date_are_required() {
        let text = r#"
[[accepted]]
key    = "HARD001|a.sas|A path"
reason = "Intentional for this study."
"#;
        assert!(Baseline::parse(text).is_err());
    }

    #[test]
    fn a_malformed_file_fails_rather_than_being_ignored() {
        // Ignoring it would mean reporting findings the team believes they
        // have already accepted, which destroys trust in the report.
        assert!(Baseline::parse("this is not toml {{{").is_err());
    }

    #[test]
    fn an_empty_file_is_valid_and_accepts_nothing() {
        let baseline = Baseline::parse("").expect("parses");
        assert!(baseline.is_empty());
    }

    #[test]
    fn acceptances_that_matched_nothing_are_reported() {
        let baseline = Baseline::parse(ONE).expect("parses");
        let stale = baseline.unmatched(&["HARD001|b.sas|Other".to_string()]);
        assert_eq!(stale.len(), 1, "the MedDRA acceptance matched nothing");
    }

    #[test]
    fn a_matched_acceptance_is_not_reported_as_stale() {
        let baseline = Baseline::parse(ONE).expect("parses");
        let live = vec![
            "TRACE004|programs/01_sdtm_dm.sas|DICT.MEDDRA_MAP is a starting input to this study"
                .to_string(),
        ];
        assert!(baseline.unmatched(&live).is_empty());
    }
}
