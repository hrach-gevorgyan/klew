//! Rules about evidence and ordering: whether the log still proves anything,
//! and whether a step reads what the code says it reads.

use std::collections::BTreeMap;

use klew_model::{Evidence, FindingCategory, RuleId, Severity, SourceSpan};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// GPP021 — logging switched off.
///
/// `NONOTES` and `NOSOURCE` make the log smaller and make it useless as
/// evidence. In a regulated setting the log is what proves a run happened and
/// what it did; a study that suppresses it has removed the artefact an
/// inspector asks for.
pub struct SuppressedLogging;

impl Rule for SuppressedLogging {
    fn id(&self) -> RuleId {
        RuleId::new("GPP021")
    }
    fn name(&self) -> &'static str {
        "Log suppressed or redirected away"
    }
    fn looks_for(&self) -> &'static str {
        "Programs that suppress log messages, so the log proves nothing about what happened"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "places where logging is switched off"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Critical
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            // The log sent somewhere nobody keeps. More complete than any
            // option — `options nonotes` thins the log, this removes it —
            // and invisible to the option scan below, which is why a study
            // could redirect its whole log and pass this check.
            for at in crate::rules::statements::log_redirects(program) {
                if context.is_ignored("GPP021", "PRINTTO") {
                    continue;
                }
                drafts.push(
                    DraftBuilder::at(
                        at,
                        Evidence::SuppressedLogging {
                            option: "PROC PRINTTO".to_string(),
                        },
                    )
                    .title("The log is redirected away from the run".to_string())
                    .labelled(format!("{} — proc printto log=", program.path))
                    .detail(
                        "`proc printto log=` sends the log somewhere else for the rest of the \
                         session. Whatever the steps after it did, the run's own record of it \
                         is not in the file anybody will read afterwards.",
                    )
                    .remedy(
                        "If the redirect is deliberate — a wrapper collecting logs per \
                         program — make sure the file it writes to is kept with the run. If it \
                         is left over from debugging, remove it. A bare `proc printto;` restores \
                         the default destination.",
                    )
                    .build(),
                );
            }

            for setting in crate::rules::statements::options_in(program) {
                let what = match setting.name.as_str() {
                    "NONOTES" => "NONOTES stops the log recording what each step did",
                    "NOSOURCE" => "NOSOURCE stops the log recording the code that ran",
                    "NOSOURCE2" => "NOSOURCE2 stops the log recording included code",
                    "ERRORS" if setting.value == "0" => {
                        "ERRORS=0 stops the log printing error detail"
                    }
                    _ => continue,
                };
                if context.is_ignored("GPP021", &setting.name) {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        setting.at,
                        Evidence::SuppressedLogging {
                            option: setting.name.clone(),
                        },
                    )
                    .title(format!("Logging is switched off by {}", setting.name))
                    .labelled(format!(
                        "{} at {}:{}",
                        setting.name,
                        context.file_path(setting.at.file),
                        setting.at.line_start
                    ))
                    .detail(format!(
                        "{what}. The log is what proves a run happened and what it did — in a \
                         regulated setting it is the artefact an inspector asks for, and this \
                         removes part of it."
                    ))
                    .remedy(
                        "Turn it back on. If the log is genuinely too large, cut it by fixing \
                         what fills it rather than by recording less.",
                    )
                    .build(),
                );
            }
        }

        drafts
    }
}

/// SAFE020 — a step whose input Klew cannot name, because the code did not.
///
/// `set;` with no dataset, or `proc sort;` with no `data=`, reads `_LAST_` —
/// whatever the previous step happened to create. It works until someone
/// inserts a step above it, and then it reads something else with no error.
///
/// Built on the diagnostics the extractor already emits for exactly this, so
/// the finding and the coverage note can never disagree about what was found.
pub struct ImplicitDatasetReference;

impl Rule for ImplicitDatasetReference {
    fn id(&self) -> RuleId {
        RuleId::new("SAFE020")
    }
    fn name(&self) -> &'static str {
        "Step uses the last dataset created instead of naming one"
    }
    fn looks_for(&self) -> &'static str {
        "Steps naming no dataset, which take whichever one the step above happened to create"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "steps that rely on _LAST_"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .graph
            .diagnostics()
            .iter()
            .filter(|d| d.message.contains("_LAST_"))
            // A diagnostic without a span cannot become a finding: C5 says
            // every finding carries one, and there is nowhere to send a reader
            // without it.
            .filter_map(|d| d.span.map(|span| (d, span)))
            .filter(|(_, span)| !context.is_ignored("SAFE020", &context.file_path(span.file)))
            .map(|(diagnostic, span)| {
                DraftBuilder::at(
                    span,
                    Evidence::ImplicitReference {
                        detail: diagnostic.message.clone(),
                    },
                )
                .title("A step reads whatever ran before it".to_string())
                .labelled(format!(
                    "{}:{}",
                    context.file_path(span.file),
                    span.line_start
                ))
                .detail(
                    "The step names no input, so SAS gives it _LAST_ — whichever dataset the \
                     step before it created. That works until someone inserts a step above, and \
                     then it reads something else without any error.",
                )
                .remedy(
                    "Name the dataset. It is also what makes the lineage followable: Klew \
                     cannot trace a reference the code does not make.",
                )
                .build()
            })
            .collect()
    }
}

/// SAFE021 — a program reading a dataset it writes later in the same file.
///
/// The read gets whatever the previous run left behind. On the first run it
/// fails or reads nothing; on every run after that it quietly reads the last
/// run's numbers, which is worse because it succeeds.
pub struct ReadBeforeWrite;

impl Rule for ReadBeforeWrite {
    fn id(&self) -> RuleId {
        RuleId::new("SAFE021")
    }
    fn name(&self) -> &'static str {
        "Dataset read at the top and rebuilt lower down in the same program"
    }
    fn looks_for(&self) -> &'static str {
        "A dataset read near the top of a program and written further down, so the read takes whatever the last run left behind"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "datasets read before the same program writes them"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            // Earliest read and earliest write of each name, in source order.
            let mut first_read: BTreeMap<String, SourceSpan> = BTreeMap::new();
            let mut first_write: BTreeMap<String, SourceSpan> = BTreeMap::new();

            for fact in &program.parsed.facts {
                // This program's own file only. Facts from an included macro
                // body belong to the program that calls it, but their spans
                // are in the macro's file — and a macro called twice with
                // different arguments contributes a read from one call and a
                // write from another. Comparing those line numbers says
                // nothing, and it reported four of them on messy_study before
                // this guard existed.
                if fact.span().file != program.file {
                    continue;
                }
                match fact {
                    klew_sas::Fact::Reads { dataset, at, .. } if dataset.is_verifiable() => {
                        first_read.entry(dataset.name.clone()).or_insert(*at);
                    }
                    klew_sas::Fact::Writes { dataset, at, .. } if dataset.is_verifiable() => {
                        first_write.entry(dataset.name.clone()).or_insert(*at);
                    }
                    _ => {}
                }
            }

            for (name, read_at) in &first_read {
                let Some(write_at) = first_write.get(name) else {
                    continue;
                };
                // Only where the write is genuinely later. One step doing both
                // is SAFE001, and reporting it here as well would double it.
                if write_at.line_start <= read_at.line_start {
                    continue;
                }
                if context.is_ignored("SAFE021", name) {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        *read_at,
                        Evidence::ReadBeforeWrite {
                            dataset: name.clone(),
                            read_at: *read_at,
                            written_at: *write_at,
                        },
                    )
                    .title(format!("{name} is read before this program writes it"))
                    .labelled(format!(
                        "{name} — read at line {}, written at line {}",
                        read_at.line_start, write_at.line_start
                    ))
                    .detail(
                        "The read happens first, so it gets whatever the previous run left \
                         behind. The first run fails or reads nothing; every run after that \
                         reads the last run's numbers, which is worse because it succeeds.",
                    )
                    .remedy(
                        "Check the order. Where picking up the previous version is deliberate, \
                         give it a different name and say so — nothing else in the file does.",
                    )
                    .build(),
                );
            }
        }

        drafts
    }
}
