//! Rules about work the study does not need to do.
//!
//! These are the most heuristic rules Klew has, and their text says so. A
//! suggestion a reviewer dismisses in five seconds is cheap; an assertion that
//! turns out to be wrong costs the tool its credibility.

use std::collections::HashMap;

use klew_lexer::TokenKind;
use klew_model::{Evidence, FindingCategory, RuleId, Severity, SourceSpan};
use klew_sas::{BlockKind, Fact};

use crate::{
    context::{AnalysisContext, ProgramView},
    rule::{Draft, DraftBuilder, Rule},
};

/// EFF001 — the same dataset sorted twice by the same variables, with nothing
/// written in between.
///
/// Sorting is often the dominant cost in a clinical run, so this is a concrete
/// saving. Comparing the BY variables is what keeps it honest: sorting the
/// same dataset by *different* keys is not redundant, and a rule that missed
/// that would fire on ordinary code.
pub struct RedundantSort;

impl Rule for RedundantSort {
    fn id(&self) -> RuleId {
        RuleId::new("EFF001")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "redundant sorts"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Efficiency
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            // (dataset, by-variables) -> where we last saw that exact sort.
            let mut seen: HashMap<(String, String), SourceSpan> = HashMap::new();

            for sort in sorts_in(program) {
                let key = (sort.dataset.clone(), sort.by.clone());

                if let Some(first) = seen.get(&key).copied() {
                    let Some(entity) = context
                        .graph
                        .find(klew_model::EntityKind::Dataset, &sort.dataset)
                    else {
                        continue;
                    };

                    drafts.push(
                        DraftBuilder::at(
                            first,
                            Evidence::RedundantSort {
                                dataset: entity.id,
                                first,
                                second: sort.span,
                            },
                        )
                        .also_at(sort.span)
                        .title(format!(
                            "{} is sorted twice by the same variables",
                            sort.dataset
                        ))
                        .labelled(sort.dataset.clone())
                        .detail(format!(
                            "Sorted by `{}` at line {}, then by the same variables again at \
                             line {}, and nothing changes the dataset in between. The second \
                             sort does no work. On a large dataset that is real run time for \
                             nothing.",
                            sort.by, first.line_start, sort.span.line_start
                        ))
                        .remedy(format!("Delete the sort at line {}.", sort.span.line_start))
                        .about(entity.id)
                        .build(),
                    );
                    seen.remove(&key);
                } else {
                    seen.insert(key, sort.span);
                }
            }
        }

        drafts
    }
}

struct SortStep {
    dataset: String,
    by: String,
    span: SourceSpan,
}

/// PROC SORT steps in one program, in source order, with their BY variables.
///
/// A write to the dataset clears what we know about it: sorting, changing the
/// data, and sorting again is not redundant.
fn sorts_in(program: &ProgramView) -> Vec<SortStep> {
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        let BlockKind::ProcStep { name } = &block.kind else {
            continue;
        };
        if !name.eq_ignore_ascii_case("SORT") {
            continue;
        }

        let range = block.tokens.start as usize
            ..(block.tokens.end as usize).min(program.lexed.tokens.len());
        let Some(tokens) = program.lexed.tokens.get(range) else {
            continue;
        };
        let source = &program.lexed.source;

        // An `out=` makes this a copy rather than an in-place sort, so it is
        // not the same dataset being sorted twice.
        let has_out = tokens
            .iter()
            .any(|t| t.text(source).eq_ignore_ascii_case("out"));
        if has_out {
            continue;
        }

        let dataset = option_value(tokens, source, "data");
        let by = statement_text(tokens, source, "by");

        if let (Some(dataset), Some(by)) = (dataset, by) {
            out.push(SortStep {
                dataset: klew_sas::normalize_dataset(&dataset),
                by: by.to_ascii_lowercase(),
                span: block.span,
            });
        }
    }

    out
}

fn option_value(tokens: &[klew_lexer::Token], source: &str, option: &str) -> Option<String> {
    let mut index = 0;
    while index < tokens.len() {
        if tokens[index].text(source).eq_ignore_ascii_case(option) {
            let equals = tokens[index + 1..].iter().find(|t| !t.is_trivia())?;
            if equals.text(source) == "=" {
                let start = tokens[index + 1..]
                    .iter()
                    .position(|t| t.text(source) == "=")?
                    + index
                    + 2;
                let value: String = tokens[start..]
                    .iter()
                    .skip_while(|t| t.is_trivia())
                    .take_while(|t| {
                        matches!(t.kind, TokenKind::Word | TokenKind::MacroVarRef { .. })
                            || t.text(source) == "."
                    })
                    .map(|t| t.text(source))
                    .collect();
                if !value.is_empty() {
                    return Some(value);
                }
            }
        }
        index += 1;
    }
    None
}

/// The body of a statement beginning with `keyword`, normalized to single
/// spaces so `by a b` and `by  a  b` compare equal.
fn statement_text(tokens: &[klew_lexer::Token], source: &str, keyword: &str) -> Option<String> {
    let start = tokens
        .iter()
        .position(|t| t.text(source).eq_ignore_ascii_case(keyword))?;
    let words: Vec<String> = tokens[start + 1..]
        .iter()
        .take_while(|t| t.kind != TokenKind::Semicolon)
        .filter(|t| !t.is_trivia())
        .map(|t| t.text(source).to_string())
        .collect();

    (!words.is_empty()).then(|| words.join(" "))
}

/// EFF002 — the same dataset read several times in one program.
///
/// Two reads is ordinary — a summary pass and a detail pass answer different
/// questions and cannot come from one table. The default threshold is three
/// for that reason; below it the rule fires on well-written code.
pub struct RepeatedRead;

impl Rule for RepeatedRead {
    fn id(&self) -> RuleId {
        RuleId::new("EFF002")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "datasets read repeatedly"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Efficiency
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context.thresholds.count("EFF002.min_reads", 3);
        let mut drafts = Vec::new();

        for program in &context.programs {
            let mut reads: HashMap<String, (u32, SourceSpan)> = HashMap::new();

            for fact in &program.parsed.facts {
                if let Fact::Reads { dataset, at, .. } = fact {
                    let entry = reads.entry(dataset.name.clone()).or_insert((0, *at));
                    entry.0 += 1;
                }
            }

            let mut ordered: Vec<_> = reads.into_iter().collect();
            ordered.sort_by(|a, b| a.0.cmp(&b.0));

            for (name, (count, span)) in ordered {
                if count < threshold || context.is_ignored("EFF002", &name) {
                    continue;
                }
                let Some(entity) = context.graph.find(klew_model::EntityKind::Dataset, &name)
                else {
                    continue;
                };

                drafts.push(
                    DraftBuilder::at(
                        span,
                        Evidence::RepeatedRead {
                            dataset: entity.id,
                            reads: count,
                        },
                    )
                    .title(format!("{name} is read {count} times in one program"))
                    // Program, dataset and count go on the row. Naming one of
                    // them here stated it of every other row on the card
                    // (D035).
                    // Not the program: the row already carries its location.
                    .labelled(format!("{name} — {count} times"))
                    .detail(
                        "Opening a dataset several times in one program is several full passes \
                         where one might do. Often it is the clearest way to write it, and on a \
                         small dataset it costs nothing.",
                    )
                    .remedy(
                        "Only worth changing where the dataset is large. Where it is, see \
                         whether one pass with by-group processing would replace the repeats. \
                         Clear code beats a marginal saving.",
                    )
                    .about(entity.id)
                    .build(),
                );
            }
        }

        drafts
    }
}

/// EFF003 — a `set` immediately followed by a subsetting `if`.
pub struct UnsubsettedRead;

impl Rule for UnsubsettedRead {
    fn id(&self) -> RuleId {
        RuleId::new("EFF003")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "datasets read in full then discarded"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Efficiency
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            let tokens = &program.lexed.tokens;
            let source = &program.lexed.source;

            for block in &program.parsed.blocks {
                if !matches!(block.kind, BlockKind::DataStep) {
                    continue;
                }
                let range =
                    block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
                let Some(step) = tokens.get(range) else {
                    continue;
                };

                let Some((dataset, span)) = subsetting_if_after_set(step, source) else {
                    continue;
                };
                let normalized = klew_sas::normalize_dataset(&dataset);
                let Some(entity) = context
                    .graph
                    .find(klew_model::EntityKind::Dataset, &normalized)
                else {
                    continue;
                };

                drafts.push(
                    DraftBuilder::at(span, Evidence::UnsubsettedRead { dataset: entity.id })
                        .title(format!("{normalized} is read in full, then thrown away"))
                        .labelled(normalized.clone())
                        .detail(
                            "The step reads every row, then a subsetting if drops most of them. \
                             SAS still had to read them all first.",
                        )
                        .remedy(
                            "Move the condition onto the set statement as `where=(...)` so the \
                             rows never get read. Only worth it on a large dataset — and note \
                             that where and a subsetting if are not always interchangeable if \
                             the condition uses a variable created in the step.",
                        )
                        .about(entity.id)
                        .build(),
                );
            }
        }

        drafts
    }
}

/// Finds `set X;` followed directly by `if <condition>;` with no `then` — a
/// subsetting if rather than a conditional statement.
fn subsetting_if_after_set(
    tokens: &[klew_lexer::Token],
    source: &str,
) -> Option<(String, SourceSpan)> {
    let set_index = tokens
        .iter()
        .position(|t| t.kind == TokenKind::Word && t.text(source).eq_ignore_ascii_case("set"))?;

    let dataset: String = tokens[set_index + 1..]
        .iter()
        .skip_while(|t| t.is_trivia())
        .take_while(|t| {
            matches!(t.kind, TokenKind::Word | TokenKind::MacroVarRef { .. })
                || t.text(source) == "."
        })
        .map(|t| t.text(source))
        .collect();
    if dataset.is_empty() {
        return None;
    }

    let semicolon = tokens[set_index..]
        .iter()
        .position(|t| t.kind == TokenKind::Semicolon)?
        + set_index;

    let next = tokens[semicolon + 1..].iter().find(|t| !t.is_trivia())?;
    if !next.text(source).eq_ignore_ascii_case("if") {
        return None;
    }

    // A `then` makes it a conditional statement, not a subset.
    let has_then = tokens[semicolon + 1..]
        .iter()
        .take_while(|t| t.kind != TokenKind::Semicolon)
        .any(|t| t.text(source).eq_ignore_ascii_case("then"));

    (!has_then).then_some((dataset, next.span))
}
