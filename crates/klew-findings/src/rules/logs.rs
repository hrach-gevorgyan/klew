//! Rules over the logs of a real run.
//!
//! These only fire where Klew was given logs. Everything else in the tool
//! reads the source; this reads what happened when the source ran, which is
//! the one thing static analysis cannot tell you.
//!
//! Absent logs produce nothing at all — never "no errors found". A study that
//! was not given logs has an unmeasured dimension, and the report says so on
//! the Overview rather than pretending it passed.

use klew_model::{Evidence, FindingCategory, LogLevel, RuleId, Severity, SourceSpan};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// Where a log finding points. Logs are not source files, so there is no span
/// to give — this points at the program the log belongs to, which is where
/// somebody would go to fix it.
fn span_for(context: &AnalysisContext, program: Option<&String>) -> Option<SourceSpan> {
    let path = program?;
    let view = context.programs.iter().find(|p| p.path == path)?;
    view.parsed
        .facts
        .first()
        .map(|f| f.span())
        .or(Some(SourceSpan {
            file: view.file,
            line_start: 1,
            line_end: 1,
            col_start: 1,
            col_end: 1,
        }))
}

fn log_rule(
    context: &AnalysisContext,
    level: LogLevel,
    rule: &str,
) -> Vec<(String, Option<String>, Vec<klew_model::LogEntry>)> {
    context
        .logs
        .iter()
        .filter(|log| !log.unreadable)
        .filter_map(|log| {
            let matching: Vec<klew_model::LogEntry> = log
                .entries
                .iter()
                .filter(|e| e.level == level)
                .cloned()
                .collect();
            if matching.is_empty() {
                return None;
            }
            if context.is_ignored(rule, &log.path) {
                return None;
            }
            Some((log.path.clone(), log.program.clone(), matching))
        })
        .collect()
}

/// LOG001 — the run produced errors.
///
/// Includes four `NOTE:` lines SAS does not call errors: an uninitialized
/// variable, an implicit type conversion, a many-to-many merge, and a step
/// that stopped. Each is how a program produces a wrong answer while the run
/// finishes green, which is worse than a failure.
pub struct LogErrors;

impl Rule for LogErrors {
    fn id(&self) -> RuleId {
        RuleId::new("LOG001")
    }
    fn name(&self) -> &'static str {
        "Runs that did not do what the code says"
    }
    fn looks_for(&self) -> &'static str {
        "Errors in the run logs, and the notes that mean a number came out wrong while the run finished cleanly"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "logs recording something that makes the output wrong"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Critical
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        log_rule(context, LogLevel::Error, "LOG001")
            .into_iter()
            .filter_map(|(path, program, entries)| {
                let at = span_for(context, program.as_ref())?;
                Some(
                    DraftBuilder::at(
                        at,
                        Evidence::LogFindings {
                            log: path.clone(),
                            level: "error".to_string(),
                            count: entries.len() as u32,
                        },
                    )
                    .title(format!(
                        "{path} records {}",
                        plural_thing(entries.len(), "error", "errors")
                    ))
                    .labelled(format!("{path} — {}", tally(&entries)))
                    .detail(
                        "The run this log came from did not do what the code says. Some of \
                         these are lines SAS calls notes — a variable read before it was set, a \
                         value that changed type on its own, a many-to-many merge — and those \
                         are the ones that finish green and produce a wrong number.",
                    )
                    .remedy(
                        "Read the log at the lines below before trusting anything this program \
                         produced. An output built from a run with these in it has not been \
                         shown to be right.",
                    )
                    .build(),
                )
            })
            .collect()
    }
}

/// LOG002 — warnings in the log.
pub struct LogWarnings;

impl Rule for LogWarnings {
    fn id(&self) -> RuleId {
        RuleId::new("LOG002")
    }
    fn name(&self) -> &'static str {
        "Runs that finished with something off"
    }
    fn looks_for(&self) -> &'static str {
        "Warnings in the run logs, and notes where a value changed without anybody deciding it should"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "logs with warnings in them"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        log_rule(context, LogLevel::Warning, "LOG002")
            .into_iter()
            .filter_map(|(path, program, entries)| {
                let at = span_for(context, program.as_ref())?;
                Some(
                    DraftBuilder::at(
                        at,
                        Evidence::LogFindings {
                            log: path.clone(),
                            level: "warning".to_string(),
                            count: entries.len() as u32,
                        },
                    )
                    .title(format!(
                        "{path} records {}",
                        plural_thing(entries.len(), "warning", "warnings")
                    ))
                    .labelled(format!("{path} — {}", tally(&entries)))
                    .detail(
                        "A warning is SAS saying it did something other than what was asked. \
                         An unresolved macro variable is the common one, and it usually means a \
                         step ran against a name that was empty.",
                    )
                    .remedy(
                        "Read each one. A study whose logs carry warnings every run has no way \
                         to notice a new one.",
                    )
                    .build(),
                )
            })
            .collect()
    }
}

/// LOG003 — notes worth reading.
///
/// Info, and deliberately so. These are worth a look and are not evidence of
/// anything on their own; ranking them higher would train a reader to skim
/// the whole family, including LOG001.
pub struct LogNotes;

impl Rule for LogNotes {
    fn id(&self) -> RuleId {
        RuleId::new("LOG003")
    }
    fn name(&self) -> &'static str {
        "Lines in the logs worth a look"
    }
    fn looks_for(&self) -> &'static str {
        "Log messages that are ordinary on their own and occasionally the first sign of something else"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "logs with lines worth a look"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        log_rule(context, LogLevel::Note, "LOG003")
            .into_iter()
            .filter_map(|(path, program, entries)| {
                let at = span_for(context, program.as_ref())?;
                Some(
                    DraftBuilder::at(
                        at,
                        Evidence::LogFindings {
                            log: path.clone(),
                            level: "note".to_string(),
                            count: entries.len() as u32,
                        },
                    )
                    .title(format!(
                        "{path} records {}",
                        plural_thing(entries.len(), "note worth reading", "notes worth reading")
                    ))
                    .labelled(format!("{path} — {}", tally(&entries)))
                    .detail(
                        "Missing values generated, a division by zero, a step that produced no \
                         rows. Each is ordinary on its own and each is also how a table comes \
                         out empty without anybody being told.",
                    )
                    .remedy(
                        "Check the ones on programs that build something you ship. A step with \
                         zero observations is the one to look at first.",
                    )
                    .build(),
                )
            })
            .collect()
    }
}

/// The per-pattern count for one log: "3 x uninitialized variable, 1 x
/// many-to-many merge".
///
/// This is the shape a log check is read in. A card saying a log has eleven
/// problems tells a lead nothing they can act on; eleven of one pattern and one
/// of another are different mornings, and the second number is the one worth
/// walking over to somebody's desk about.
///
/// Ordered by count, then by phrase, so the same log always reads the same way
/// and the biggest number is first.
fn tally(entries: &[klew_model::LogEntry]) -> String {
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for entry in entries {
        *counts.entry(entry.what.as_str()).or_default() += 1;
    }

    let mut rows: Vec<(&str, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));

    rows.iter()
        .map(|(what, n)| {
            if *n == 1 {
                (*what).to_string()
            } else {
                format!("{n} x {what}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// English inflects the head noun, not the end of the phrase: "notes worth
/// reading", not "note worth readings". The caller passes both forms rather
/// than the code guessing where the head is.
fn plural_thing(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}
