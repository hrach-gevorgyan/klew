//! Turns the page's decisions into a rewritten report.
//!
//! The page sends only what was decided — a few KB — never the report itself.
//! The first version of this app sent the whole 1.26 MB document back on every
//! save and the process died; this process already holds the audit those
//! decisions belong to, so it has everything it needs without the page
//! resending it.

use std::sync::Arc;

use klew_model::{Review, ReviewStatus};

use crate::server::Shared;

/// Applies the decisions in `body` to the held audit and writes the report and
/// its JSON where they already live. Returns what to tell the reader.
pub fn write_back(shared: &Arc<Shared>, body: &str) -> String {
    let Some(path) = shared.report.lock().ok().and_then(|held| held.clone()) else {
        return "Nothing to save yet.".to_string();
    };
    let Some(mut audit) = shared.audit.lock().ok().and_then(|held| held.clone()) else {
        return "Nothing to save yet.".to_string();
    };

    let decisions = parse(body);
    let recorded = decisions.len();
    apply(&mut audit, &decisions);

    let html = match klew_report::render_html(&audit) {
        Ok(html) => html,
        Err(error) => return format!("Could not build the report: {error}"),
    };
    if let Err(error) = std::fs::write(&path, html) {
        return format!("Could not save: {error}");
    }
    // The JSON beside it is what a machine reads, and it would otherwise hold
    // the decisions from before this save.
    if let Ok(json) = klew_report::render_json(&audit) {
        let _ = std::fs::write(path.with_extension("json"), json);
    }
    if let Ok(mut held) = shared.audit.lock() {
        *held = Some(audit);
    }

    format!(
        "Saved to {} — {} decision(s) in it",
        path.display(),
        recorded
    )
}

/// One decision, as the page sent it.
struct Decision {
    key: String,
    review: Review,
}

/// Puts every decision onto the finding or occurrence it names, and carries
/// forward anything that named a finding this run did not produce — the same
/// rule the command line applies, so a report saved from the window and one
/// saved from `klew-review.json` behave alike.
fn apply(audit: &mut klew_model::AuditResult, decisions: &[Decision]) {
    let held = |key: &str| decisions.iter().find(|d| d.key == key).map(|d| &d.review);

    for finding in &mut audit.findings {
        finding.review = held(&finding.key).cloned();
        for instance in &mut finding.instances {
            instance.review = held(&instance.key).cloned();
        }
    }

    let mut matched: Vec<&str> = Vec::new();
    for finding in &audit.findings {
        matched.push(&finding.key);
        for instance in &finding.instances {
            matched.push(&instance.key);
        }
    }
    audit.reviews_unmatched = decisions
        .iter()
        .filter(|d| !matched.iter().any(|live| *live == d.key))
        .map(|d| klew_model::ReviewEntry {
            key: d.key.clone(),
            review: d.review.clone(),
        })
        .collect();
}

/// Reads the decisions out of the page's JSON body: `{"reviews":[...]}`.
///
/// Hand-read rather than parsed with a library: the shape is one this file
/// defines end to end, on both sides of the wire, and a malformed entry is
/// skipped rather than guessed at — one bad decision must not cost the rest.
fn parse(body: &str) -> Vec<Decision> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find("\"key\":") {
        rest = &rest[at..];
        let Some(key) = field(rest, "key") else {
            break;
        };
        let status = match field(rest, "status").as_deref() {
            Some("in_review") => ReviewStatus::InReview,
            Some("closed") => ReviewStatus::Closed,
            _ => ReviewStatus::Open,
        };
        let who = field(rest, "who").unwrap_or_default();
        let reason = field(rest, "reason").unwrap_or_default();
        let date = field(rest, "date").unwrap_or_else(crate::stamp::today);

        // Open is the absence of a decision; recording one would make an
        // untouched finding look reviewed.
        if status != ReviewStatus::Open {
            out.push(Decision {
                key,
                review: Review {
                    status,
                    reason,
                    who,
                    date,
                },
            });
        }
        rest = &rest["\"key\":".len()..];
    }
    out
}

fn field(body: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":");
    let start = body.find(&key)? + key.len();
    let rest = body.get(start..)?.trim_start();
    let mut chars = rest.char_indices();
    if chars.next()?.1 != '"' {
        return None;
    }

    let mut out = String::new();
    let mut escaped = false;
    for (_, ch) in chars {
        if escaped {
            out.push(match ch {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_decisions_list_is_read_whole() {
        // A reason containing "]" must not be mistaken for the end of the
        // list — a naive "find the last bracket" would truncate here.
        let body = r#"{"reviews":[
            {"key":"A|a.sas|x","status":"closed","reason":"see appendix [2]","who":"L","date":"2026-08-06"},
            {"key":"B|b.sas|y","status":"in_review","reason":"","who":"L","date":"2026-08-06"}
        ]}"#;
        let decisions = parse(body);
        assert_eq!(decisions.len(), 2);
        assert!(decisions.iter().any(|d| d.key == "B|b.sas|y"));
    }

    #[test]
    fn open_is_dropped_rather_than_recorded() {
        let body = r#"{"reviews":[{"key":"A|a.sas|x","status":"open","who":"L","date":"d"}]}"#;
        assert!(parse(body).is_empty());
    }

    #[test]
    fn every_occurrence_gets_its_own_decision() {
        use klew_model::*;
        let span = SourceSpan {
            file: FileId(0),
            line_start: 1,
            line_end: 1,
            col_start: 1,
            col_end: 1,
        };
        let mut audit: AuditResult = serde_json::from_str(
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

        audit.findings.push(Finding {
            id: FindingId(1),
            rule: RuleId::new("DUP001"),
            kind: FindingKind::Problem,
            review: None,
            key: "DUP001|a.sas|dup".to_string(),
            severity: Severity::High,
            category: FindingCategory::Maintainability,
            title: "dup".to_string(),
            detail: "d".to_string(),
            remedy: None,
            locations: vec![span],
            instances: vec![
                FindingInstance {
                    at: span,
                    label: "one".to_string(),
                    key: "DUP001|a.sas|one".to_string(),
                    review: None,
                },
                FindingInstance {
                    at: span,
                    label: "two".to_string(),
                    key: "DUP001|b.sas|two".to_string(),
                    review: None,
                },
            ],
            summary: None,
            entities: Vec::new(),
            evidence: Evidence::Duplication {
                clone_group: 1,
                token_count: 10,
                occurrences: 2,
            },
            snippet: None,
        });

        let decisions = parse(
            r#"{"reviews":[{"key":"DUP001|a.sas|one","status":"closed","reason":"r","who":"L","date":"d"}]}"#,
        );
        apply(&mut audit, &decisions);

        let finding = &audit.findings[0];
        assert_eq!(
            finding.instances[0].review.as_ref().unwrap().status,
            ReviewStatus::Closed
        );
        assert!(
            finding.instances[1].review.is_none(),
            "the sibling occurrence must not move with it"
        );
    }
}
