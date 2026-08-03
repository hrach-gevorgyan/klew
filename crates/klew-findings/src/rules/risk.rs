//! Rules about structural risk.

use klew_model::{DiagnosticKind, EntityKind, Evidence, FindingCategory, RuleId, Severity};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// RISK001 — "if this one macro is wrong, twenty-three programs produce wrong
/// output". The clearest translation of structure into business risk.
pub struct SinglePointOfFailure;

impl Rule for SinglePointOfFailure {
    fn id(&self) -> RuleId {
        RuleId::new("RISK001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context.thresholds.count("RISK001.fan_in_threshold", 10);

        context
            .graph
            .entities()
            .iter()
            .filter(|entity| matches!(entity.kind, EntityKind::Macro | EntityKind::Dataset))
            .filter(|entity| !context.is_ignored("RISK001", &entity.name))
            .filter_map(|entity| {
                let fan_in = context.graph.fan_in(entity.id);
                if fan_in < threshold {
                    return None;
                }
                let dependents: Vec<_> = context.graph.dependents(entity.id).into_iter().collect();
                let span = entity.defined_at.or_else(|| {
                    context
                        .graph
                        .edges()
                        .iter()
                        .find(|e| e.to == entity.id)
                        .map(|e| e.at)
                })?;

                let noun = if entity.kind == EntityKind::Macro {
                    "macro"
                } else {
                    "dataset"
                };

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::SinglePointOfFailure {
                            dependents: dependents.clone(),
                            fan_in,
                        },
                    )
                    .title(format!(
                        "{} other places depend on the {noun} {}",
                        fan_in, entity.name
                    ))
                    .detail(format!(
                        "{} is used in {fan_in} places across this study. That is not wrong — \
                         it is what shared code is for — but it does mean a mistake in it \
                         produces wrong numbers in {fan_in} places at once, and nothing in the \
                         output would obviously point back here.",
                        entity.name
                    ))
                    .remedy(format!(
                        "Make sure {} is the best-tested thing in the study. If it has no \
                         test program of its own, it is carrying more weight than it can hold.",
                        entity.name
                    ))
                    // Severity scales: twice the threshold is a different
                    // conversation from just over it.
                    .severity(if fan_in >= threshold * 2 {
                        Severity::Critical
                    } else {
                        Severity::High
                    })
                    .about(entity.id)
                    .about_all(dependents)
                    .build(),
                )
            })
            .collect()
    }
}

/// RISK002 — complex *and* undocumented. Either alone is usually fine.
pub struct ComplexityHotspot;

impl Rule for ComplexityHotspot {
    fn id(&self) -> RuleId {
        RuleId::new("RISK002")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let complexity_threshold = context.thresholds.count("RISK002.complexity_threshold", 20);
        let comment_threshold = context
            .thresholds
            .get("RISK002.comment_ratio_threshold", 0.05);

        context
            .programs
            .iter()
            .filter_map(|program| {
                let metrics = context.metrics_of(program.entity)?;
                if metrics.cyclomatic_complexity < complexity_threshold
                    || metrics.comment_ratio >= comment_threshold
                {
                    return None;
                }

                let entity = context.graph.entity(program.entity)?;
                let span = entity
                    .defined_at
                    .or_else(|| first_span_of(context, program.file))?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::ComplexityHotspot {
                            complexity: metrics.cyclomatic_complexity,
                            comment_ratio: metrics.comment_ratio,
                        },
                    )
                    .title(format!(
                        "{} has a lot of branching and almost no comments",
                        program.path
                    ))
                    .detail(format!(
                        "This program has {} decision points — %if, if/then, where, by-group \
                         handling — and only {:.0}% of its lines are comments. Either on its \
                         own would be fine. Together they mean the next person to open it has \
                         to reconstruct the logic from the code, which is where errors get \
                         introduced during a rush.",
                        metrics.cyclomatic_complexity,
                        metrics.comment_ratio * 100.0,
                    ))
                    .remedy(
                        "You do not need to rewrite it. Add a short header saying what it \
                         produces and what the tricky conditions are, and comment the two or \
                         three branches you would have to explain out loud to a colleague.",
                    )
                    .severity(
                        if metrics.cyclomatic_complexity >= complexity_threshold * 2 {
                            Severity::High
                        } else {
                            Severity::Medium
                        },
                    )
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}

/// RISK003 — execution order undefined, refactoring hazardous.
pub struct CircularDependency;

impl Rule for CircularDependency {
    fn id(&self) -> RuleId {
        RuleId::new("RISK003")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .graph
            .cycles()
            .into_iter()
            .filter_map(|cycle| {
                let names: Vec<String> = cycle.iter().map(|id| context.entity_name(*id)).collect();
                let span = cycle.iter().find_map(|id| {
                    context
                        .graph
                        .entity(*id)
                        .and_then(|e| e.defined_at)
                        .or_else(|| {
                            context
                                .graph
                                .edges()
                                .iter()
                                .find(|e| e.from == *id)
                                .map(|e| e.at)
                        })
                })?;

                // Written as a loop rather than a list. "A, B depend on each
                // other" is a fact the reader then has to draw; "A needs B,
                // and B needs A" is the same fact already drawn.
                let loop_text = {
                    let mut path = names.clone();
                    if let Some(first) = names.first() {
                        path.push(first.clone());
                    }
                    path.join(" needs ")
                };

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::CircularDependency {
                            cycle: cycle.clone(),
                        },
                    )
                    .title(format!(
                        "{} and {} depend on each other in a loop",
                        names.first().map(String::as_str).unwrap_or("?"),
                        if cycle.len() == 2 {
                            names.get(1).map(String::as_str).unwrap_or("?").to_string()
                        } else {
                            format!("{} others", cycle.len() - 1)
                        }
                    ))
                    .detail(format!(
                        "{loop_text}. Because the loop closes, there is no order in which all \
                         of these are fully set up before the others use them — whichever runs \
                         first sees the other half-finished. In practice it works today only \
                         because of the order things happen to be called in, and changing any \
                         one of them can break the others in ways the log will not obviously \
                         blame on this."
                    ))
                    .remedy(
                        "Find the one link that closes the loop and break it. Usually that \
                         means moving the shared thing — the %let block, the format, the lookup \
                         dataset — into its own file that both sides include, so neither has \
                         to reach into the other.",
                    )
                    .about_all(cycle)
                    .build(),
                )
            })
            .collect()
    }
}

/// RISK004 — complex, undocumented and untouched.
///
/// Per D010 this describes the program, never the person who wrote it. There
/// is no author in the evidence and none in the text.
pub struct StaleComplexProgram;

impl Rule for StaleComplexProgram {
    fn id(&self) -> RuleId {
        RuleId::new("RISK004")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let complexity_threshold = context.thresholds.count("RISK004.complexity_threshold", 20);
        let comment_threshold = context
            .thresholds
            .get("RISK004.comment_ratio_threshold", 0.05);
        let months = context.thresholds.get("RISK004.months_untouched", 12.0);
        let stale_after_days = months * 30.44;

        context
            .programs
            .iter()
            .filter_map(|program| {
                let metrics = context.metrics_of(program.entity)?;
                // No file date means this rule has nothing to say. Silence is
                // the honest output, not a finding based on a guessed age.
                let modified = metrics.last_modified?;
                let days = ((context.now - modified).max(0) as f32) / 86_400.0;

                if metrics.cyclomatic_complexity < complexity_threshold
                    || metrics.comment_ratio >= comment_threshold
                    || days < stale_after_days
                {
                    return None;
                }

                let span = context
                    .graph
                    .entity(program.entity)
                    .and_then(|e| e.defined_at)
                    .or_else(|| first_span_of(context, program.file))?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::StaleComplexProgram {
                            complexity: metrics.cyclomatic_complexity,
                            comment_ratio: metrics.comment_ratio,
                            days_since_modified: days as u32,
                        },
                    )
                    .title(format!(
                        "Nobody has opened {} in {} months, and it is complicated",
                        program.path,
                        (days / 30.44) as u32
                    ))
                    .detail(format!(
                        "{} decision points, {:.0}% comments, untouched for {} months. The \
                         combination matters more than any one part: this is a program nobody \
                         currently holds in their head, and the code does not explain itself. \
                         If a query lands on it during a submission, whoever picks it up starts \
                         from nothing.",
                        metrics.cyclomatic_complexity,
                        metrics.comment_ratio * 100.0,
                        (days / 30.44) as u32
                    ))
                    .remedy(
                        "Cheapest insurance in the study: half an hour reading it now, while \
                         there is no deadline, and a header written down while it is fresh.",
                    )
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}

/// RISK005 — honest reporting of Klew's own coverage.
pub struct UnparseableProgram;

impl Rule for UnparseableProgram {
    fn id(&self) -> RuleId {
        RuleId::new("RISK005")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn kind(&self) -> klew_model::FindingKind {
        klew_model::FindingKind::Limitation
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .programs
            .iter()
            .filter_map(|program| {
                // Only the diagnostics that mean facts were probably lost. An
                // unknown proc or an implicit step terminator is normal SAS
                // and says nothing about coverage.
                let severe: Vec<_> = program
                    .parsed
                    .diagnostics
                    .iter()
                    .filter(|d| {
                        matches!(
                            d.kind,
                            DiagnosticKind::UnterminatedString
                                | DiagnosticKind::UnterminatedComment
                                | DiagnosticKind::UnreadableFile
                                | DiagnosticKind::RecursionLimitReached
                                | DiagnosticKind::TokenLimitReached
                        )
                    })
                    .collect();

                let first = severe.first()?;
                let span = first
                    .span
                    .or_else(|| first_span_of(context, program.file))?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::UnparseableProgram {
                            diagnostics: severe.len() as u32,
                            first_message: first.message.clone(),
                        },
                    )
                    .title(format!("Klew could not finish reading {}", program.path))
                    .detail(format!(
                        "Klew stopped understanding this file part way through: {}. Anything \
                         below that point was not analysed, so this program may have problems \
                         that are simply not in this report, and its lineage is incomplete.",
                        first.message
                    ))
                    .remedy(
                        "If SAS runs this file without complaint, then Klew has the bug and \
                         this is worth reporting. If SAS also complains, the file has an \
                         unclosed quote or comment that is worth fixing regardless.",
                    )
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}

/// First token position in a file, as a fallback location. Shared, because
/// several rules describe a whole program and still need a span to point at.
pub(crate) fn first_span_of(
    context: &AnalysisContext,
    file: klew_model::FileId,
) -> Option<klew_model::SourceSpan> {
    context
        .program_by_file(file)
        .and_then(|program| program.lexed.tokens.first())
        .map(|token| token.span)
}
