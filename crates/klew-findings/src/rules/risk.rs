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
    fn name(&self) -> &'static str {
        "Macro or dataset many programs depend on"
    }
    fn looks_for(&self) -> &'static str {
        "A dataset or piece of shared code so widely used that one mistake in it reaches many results at once"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context.thresholds.count("RISK001.fan_in_threshold", 10);

        context
            .graph
            .entities()
            .iter()
            .filter(|entity| matches!(entity.kind, EntityKind::Macro | EntityKind::Dataset))
            .filter(|entity| !context.is_ignored("RISK001", &entity.name))
            .filter(|entity| !is_expected_hub(entity))
            // A macro that writes no data cannot make a number wrong, however
            // many programs call it.
            .filter(|entity| entity.kind != EntityKind::Macro || writes_data(context, entity))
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
                        "Used in {fan_in} places. That is what shared code is for, but a \
                         mistake in it produces wrong numbers in {fan_in} places at once, and \
                         nothing in the output points back here."
                    ))
                    .remedy(format!(
                        "Make {} the best-tested thing in the study. With no test program of \
                         its own it carries more weight than it can hold.",
                        entity.name
                    ))
                    // One severity, and it is the one the rule advertises.
                    // This scaled to High and Critical while the rule declared
                    // Medium, so the checklist row understated every finding
                    // beneath it. Fan-in is on the row; a reader who wants to
                    // know how widely a mistake would reach can read the
                    // number rather than infer it from a badge.
                    .about(entity.id)
                    .about_all(dependents)
                    .build(),
                )
            })
            .collect()
    }
}

/// Datasets whose high fan-in is the study's design working, not a risk.
///
/// ADSL is read by every table in every study built this way — that is what a
/// subject-level dataset is for. Reporting it as a single point of failure is
/// true in the narrow sense and useless: it fires on every study on earth, and
/// a High that fires everywhere teaches a reader to skip Highs, which then
/// hides the ones that are real.
///
/// Matched on the member name, so `ADAM.ADSL` and a shop's own library prefix
/// both count. Shops with other structural hubs add them under
/// `[rules.RISK001] ignore_entities`; this is the shipped default, not the
/// whole list.
fn is_expected_hub(entity: &klew_model::Entity) -> bool {
    if entity.kind != EntityKind::Dataset {
        return false;
    }
    let member = entity.name.rsplit('.').next().unwrap_or(&entity.name);
    matches!(member, "ADSL")
}

/// Whether a macro can put a wrong number in an output.
///
/// Only macros that write data can. `%std_titles` sets titles, `%style_open`
/// opens a destination, `%assert_exists` stops the run — thirteen or thirty-two
/// programs calling one of those is the study being well factored, which is the
/// thing every guideline asks for. Reporting it as a risk tells a team their
/// shared code is shared.
///
/// This was the wrong measurement rather than the wrong threshold. Fan-in on a
/// utility macro counts how widely a good idea was reused; fan-in on a macro
/// that derives a variable counts how many results one mistake reaches. Only
/// the second is what RISK001 means to say (D040).
///
/// **Read from the macro's body, not from a graph edge.** This asked whether
/// the macro entity owned a `Writes` edge, and writes are attributed to the
/// program file — every macro in every fixture owns none, including a
/// derivation macro twelve programs call. The macro half of the rule fired on
/// nothing, anywhere.
fn writes_data(context: &AnalysisContext, entity: &klew_model::Entity) -> bool {
    context
        .programs
        .iter()
        .flat_map(|program| {
            program
                .parsed
                .blocks
                .iter()
                .flat_map(|block| block.walk())
                .map(move |block| (program, block))
        })
        .filter(|(_, block)| {
            matches!(&block.kind, klew_sas::BlockKind::MacroDef { name, .. }
                if name.eq_ignore_ascii_case(&entity.name))
        })
        .any(|(program, block)| creates_a_dataset(program, block.span))
}

/// Whether anything between these lines creates a named dataset.
///
/// The discriminator D040 wanted. `%std_titles` sets titles, `%assert_exists`
/// runs a `data _null_` and stops — neither can put a wrong number in an
/// output however many programs call it. A `data adam.adlb` or a `create
/// table` can.
///
/// `_NULL_` is the case worth naming: it is a DATA step that deliberately
/// writes nowhere, and it is how most assertion and logging macros are built.
fn creates_a_dataset(program: &crate::context::ProgramView, span: klew_model::SourceSpan) -> bool {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;

    let significant: Vec<usize> = (0..tokens.len())
        .filter(|i| {
            tokens.get(*i).is_some_and(|t| {
                !t.is_trivia()
                    && t.span.line_start >= span.line_start
                    && t.span.line_end <= span.line_end
            })
        })
        .collect();

    for (position, index) in significant.iter().enumerate() {
        let Some(token) = tokens.get(*index) else {
            continue;
        };
        let word = token.text(source).to_ascii_lowercase();
        let next = significant
            .get(position + 1)
            .and_then(|i| tokens.get(*i))
            .map(|t| t.text(source).to_ascii_lowercase());

        match word.as_str() {
            // `data x;` creates one; `data _null_;` deliberately does not.
            // `data _null_;` deliberately writes nowhere, and a bare `data;`
            // names no output either. Anything else creates a dataset.
            "data" => match next.as_deref() {
                Some("_null_") | Some(";") | None => continue,
                Some(_) => return true,
            },
            // `create table x as ...`
            "create" if next.as_deref() == Some("table") => return true,
            // `proc sort ... out=x;`, `proc transpose ... out=x;`
            "out" if next.as_deref() == Some("=") => return true,
            _ => continue,
        }
    }

    false
}

/// RISK002 — complex *and* undocumented. Either alone is usually fine.
pub struct ComplexityHotspot;

impl Rule for ComplexityHotspot {
    fn id(&self) -> RuleId {
        RuleId::new("RISK002")
    }
    fn name(&self) -> &'static str {
        "Complex program with few comments"
    }
    fn looks_for(&self) -> &'static str {
        "Programs whose logic is intricate and which carry almost no comments saying what it does"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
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
                        "{} decision points and only {:.0}% comment lines. Either alone is \
                         fine; together they mean the next reader has to reconstruct the logic \
                         from the code.",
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
    fn name(&self) -> &'static str {
        "Two programs that %include each other"
    }
    fn looks_for(&self) -> &'static str {
        "Files that each include the other, so whichever runs first sees the other half-finished"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .graph
            .cycles()
            .into_iter()
            .filter_map(|cycle| {
                let names: Vec<String> = cycle.iter().map(|id| context.display_name(*id)).collect();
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
                        "{loop_text}. Whichever runs first sees the other half-defined, so \
                         this works today only by accident of call order."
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
    fn name(&self) -> &'static str {
        "Complex program not edited in a long time"
    }
    fn looks_for(&self) -> &'static str {
        "Intricate programs left unchanged for months, which are the most expensive to reopen"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    /// Staleness is measured from the file's date. A checkout that did not
    /// preserve modification times gives every program the same unknown age
    /// — and the rule, correctly refusing to guess, then produced nothing,
    /// which the report printed as "nothing here is stale".
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        context
            .metrics
            .values()
            .all(|m| m.last_modified.is_none())
            .then(|| "no file dates were available, so nothing could be aged".to_string())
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
                        "{} decision points, {:.0}% comments, untouched for {} months. Nobody \
                         currently holds it in mind and the code does not explain itself.",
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
    fn name(&self) -> &'static str {
        "Unclosed quote or comment, so the rest of the file was not read"
    }
    fn looks_for(&self) -> &'static str {
        "Programs where reading stopped part way, usually an unclosed quote or comment, so anything below was not checked"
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
                    .title(format!("{} could not be read to the end", program.path))
                    .detail(format!(
                        "Reading stopped part way through: {}. Anything below that point was \
                         not analysed, so problems there are absent from this report.",
                        first.message
                    ))
                    .remedy(
                        "If SAS runs this file without complaint, this is a Klew bug worth \
                         reporting. If SAS also complains, the file has an unclosed quote or \
                         comment worth fixing regardless.",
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
