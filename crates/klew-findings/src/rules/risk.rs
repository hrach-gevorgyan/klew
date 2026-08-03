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
                    .title(format!("{} has {fan_in} dependents", entity.name))
                    .detail(format!(
                        "The {noun} {} is depended on by {fan_in} other entities. A change \
                         to it, or an error in it, affects all of them.",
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
                    .title(format!("{} is complex and undocumented", program.path))
                    .detail(format!(
                        "{} has a cyclomatic complexity of {} against a threshold of \
                         {complexity_threshold}, and {:.1}% of its lines are comments \
                         against a floor of {:.1}%. Complex and undocumented together is \
                         what makes code unhandoverable.",
                        program.path,
                        metrics.cyclomatic_complexity,
                        metrics.comment_ratio * 100.0,
                        comment_threshold * 100.0
                    ))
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

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::CircularDependency {
                            cycle: cycle.clone(),
                        },
                    )
                    .title(format!(
                        "Circular dependency between {} entities",
                        cycle.len()
                    ))
                    .detail(format!(
                        "{} depend on each other in a cycle. Execution order is \
                             undefined and any change has to be reasoned about as a group.",
                        names.join(", ")
                    ))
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
                        "{} is complex, undocumented and untouched",
                        program.path
                    ))
                    .detail(format!(
                        "{} has a complexity of {}, {:.1}% comment lines, and has not been \
                         modified in {} months. Nobody has needed to touch it recently, \
                         which means nobody currently has it in mind.",
                        program.path,
                        metrics.cyclomatic_complexity,
                        metrics.comment_ratio * 100.0,
                        (days / 30.44) as u32
                    ))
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
                    .title(format!("{} was only partially understood", program.path))
                    .detail(format!(
                        "Klew could not fully read {}: {}. Facts after that point may be \
                         missing, so treat this program's lineage as incomplete.",
                        program.path, first.message
                    ))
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
