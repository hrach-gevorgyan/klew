//! Rules about settings and comparisons — the things that decide how the rest
//! of the code behaves, and whether a check proves anything.

use std::collections::BTreeMap;

use klew_model::{Evidence, FindingCategory, RuleId, Severity, SourceSpan};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// GPP020 — one global option given different values in different programs.
///
/// `OPTIONS` is global and sticky: whatever ran last is in force for
/// everything after it. Two programs disagreeing about `MISSING=` means the
/// character printed for a missing value depends on run order, and nothing in
/// either file says so.
///
/// Deliberately narrower than "options set outside setup". Klew cannot tell a
/// setup program from any other at this point without the role classification
/// the report attaches later, and guessing from the filename would fire on
/// half of every study. A disagreement needs no such guess: it is wrong
/// whichever program is the setup one.
pub struct InconsistentOptions;

impl Rule for InconsistentOptions {
    fn id(&self) -> RuleId {
        RuleId::new("GPP020")
    }
    fn name(&self) -> &'static str {
        "Settings that differ between programs"
    }
    fn looks_for(&self) -> &'static str {
        "Study-wide options set differently in different files, so programs behave differently for no stated reason"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "global options set to conflicting values"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // Option name -> value -> where it was set that way.
        let mut settings: BTreeMap<String, BTreeMap<String, Vec<SourceSpan>>> = BTreeMap::new();

        for program in &context.programs {
            for setting in crate::rules::statements::options_in(program) {
                // A bare switch has no value to disagree about; `NOTES` and
                // `NONOTES` are two names, not two values of one.
                if setting.value.is_empty() {
                    continue;
                }
                settings
                    .entry(setting.name)
                    .or_default()
                    .entry(setting.value)
                    .or_default()
                    .push(setting.at);
            }
        }

        settings
            .into_iter()
            .filter(|(_, values)| values.len() > 1)
            .filter(|(name, _)| !context.is_ignored("GPP020", name))
            .filter_map(|(name, values)| {
                let mut places: Vec<(String, SourceSpan)> = values
                    .iter()
                    .filter_map(|(value, spans)| spans.first().map(|s| (value.clone(), *s)))
                    .collect();
                places.sort_by_key(|(_, s)| (s.file.0, s.line_start));

                let (_, first) = places.first()?;
                let described: Vec<String> = places
                    .iter()
                    .map(|(value, span)| {
                        format!(
                            "{value} at {}:{}",
                            context.file_path(span.file),
                            span.line_start
                        )
                    })
                    .collect();

                let mut draft = DraftBuilder::at(
                    *first,
                    Evidence::ConflictingOption {
                        option: name.clone(),
                        values: values.keys().cloned().collect(),
                    },
                )
                .title(format!(
                    "The option {name} is set to {} different values",
                    values.len()
                ))
                .labelled(format!("{name} — {}", described.join(", ")))
                .detail(
                    "OPTIONS is global and sticky: whichever program ran last decides what is \
                     in force for everything after it. Two programs disagreeing means the \
                     behaviour depends on run order, and neither file says so.",
                )
                .remedy(
                    "Set it once, in the setup program, and delete the others. If a program \
                     genuinely needs a different value for one step, set it back afterwards in \
                     the same file so the change cannot escape.",
                );

                for (_, span) in places.iter().skip(1) {
                    draft = draft.also_at(*span);
                }
                Some(draft.build())
            })
            .collect()
    }
}

/// QC020 — a `PROC COMPARE` whose options let differences through.
pub struct WeakCompare;

impl Rule for WeakCompare {
    fn id(&self) -> RuleId {
        RuleId::new("QC020")
    }
    fn name(&self) -> &'static str {
        "Comparisons that allow differences"
    }
    fn looks_for(&self) -> &'static str {
        "Checks set to tolerate a margin, or which do not list what differed, so they can pass while the numbers disagree"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "comparisons that tolerate differences"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    /// Says so rather than passing. A study with no comparison has no bad
    /// one, which is true and not an answer.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        crate::rules::statements::runs_no_comparison(context).then(|| {
            "this study runs no PROC COMPARE, so there was no comparison to judge".to_string()
        })
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            for compare in crate::rules::statements::compares_in(program) {
                // The one definition, in evidence.rs, read rather than
                // repeated. This block used to test criterion, method and
                // listall and knew nothing about `id` or `keep=`/`drop=`,
                // while the QC card counted all five — so abc001's five
                // comparisons were five unfair on one screen and one
                // finding on another, and both were right by their own rule.
                let reasons = crate::evidence::unfair_because(&compare);
                if reasons.is_empty() {
                    continue;
                }
                if context.is_ignored("QC020", &compare.base) {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        compare.at,
                        Evidence::WeakComparison {
                            base: compare.base.clone(),
                            reasons: reasons.clone(),
                        },
                    )
                    .title(format!(
                        "The comparison of {} cannot show the two versions agree",
                        if compare.base.is_empty() {
                            "a dataset"
                        } else {
                            &compare.base
                        }
                    ))
                    .labelled(format!(
                        "{} — {}",
                        if compare.base.is_empty() {
                            "?"
                        } else {
                            &compare.base
                        },
                        reasons.join("; ")
                    ))
                    // The wording named only a tolerance, which was accurate
                    // while the rule tested only for one. Against a comparison
                    // whose sole fault is an `id` statement it read as
                    // nonsense.
                    .detail(
                        "A comparison narrowed like this cannot show that the two versions \
                         agree. It can pass while they disagree — about values inside the \
                         tolerance, about rows that pair up by key rather than by position, or \
                         about variables left out of the comparison — and where it does fail, \
                         the log may name nothing that differed.",
                    )
                    .remedy(
                        "Each of these is routine and each has a legitimate use, so the question \
                         is whether this one was chosen or inherited. A criterion should match a \
                         published precision, an id should be the dataset's real key, and \
                         keep/drop should name variables nobody is validating. Add listall so a \
                         failure leaves a record of what differed.",
                    )
                    // One level. The split gave a criterion High and everything
                    // else Medium, which put four of abc001's five comparisons
                    // a tier below the one they differ from only in which
                    // technique was used.
                    .severity(Severity::High)
                    .build(),
                );
            }
        }

        drafts
    }
}

/// QC021 — a comparison whose result nothing checks.
///
/// `PROC COMPARE` reports through `&SYSINFO`, and a program that never reads
/// it has run a comparison whose outcome only exists in the log. In a study
/// that runs unattended that is the same as not comparing.
pub struct UncheckedCompare;

impl Rule for UncheckedCompare {
    fn id(&self) -> RuleId {
        RuleId::new("QC021")
    }
    fn name(&self) -> &'static str {
        "Comparisons whose result nothing reads"
    }
    fn looks_for(&self) -> &'static str {
        "Checks that run and whose outcome is never tested, so a failure does not stop anything"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "comparisons whose result nothing reads"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    /// Says so rather than passing. A study with no comparison has no bad
    /// one, which is true and not an answer.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        crate::rules::statements::runs_no_comparison(context).then(|| {
            "this study runs no PROC COMPARE, so there was no comparison to judge".to_string()
        })
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            let compares = crate::rules::statements::compares_in(program);
            if compares.is_empty() {
                continue;
            }

            // `&sysinfo` anywhere in the file counts. A rule that demanded it
            // within N lines of the compare would fire on the perfectly
            // ordinary habit of checking several comparisons at the end.
            let checks_result = program.lexed.tokens.iter().any(|token| {
                token
                    .text(&program.lexed.source)
                    .eq_ignore_ascii_case("&sysinfo")
            });
            if checks_result {
                continue;
            }
            if context.is_ignored("QC021", program.path) {
                continue;
            }

            let Some(first) = compares.first() else {
                continue;
            };

            drafts.push(
                DraftBuilder::at(
                    first.at,
                    Evidence::UncheckedComparison {
                        program: program.path.to_string(),
                        comparisons: compares.len() as u32,
                    },
                )
                .title(format!(
                    "{} runs {} and never reads the result",
                    program.path,
                    plural_compare(compares.len())
                ))
                .labelled(program.path.to_string())
                .detail(
                    "PROC COMPARE reports through &SYSINFO. Where nothing reads it, the outcome \
                     exists only in the log — so an unattended run finishes green whether the \
                     datasets matched or not.",
                )
                .remedy(
                    "Read &SYSINFO straight after the compare and act on it: write it to a \
                     summary dataset, or %put a line the run can be searched for. A comparison \
                     nobody checks is a comparison nobody ran.",
                )
                .build(),
            );
        }

        drafts
    }
}

fn plural_compare(n: usize) -> String {
    if n == 1 {
        "a comparison".to_string()
    } else {
        format!("{n} comparisons")
    }
}
