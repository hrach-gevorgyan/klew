//! Rules about work the study does not need to do.
//!
//! These are the most heuristic rules Klew has, and their text says so. A
//! suggestion a reviewer dismisses in five seconds is cheap; an assertion that
//! turns out to be wrong costs the tool its credibility.

use std::collections::HashMap;

use klew_lexer::TokenKind;
use klew_model::{Evidence, FindingCategory, RuleId, Severity, SourceSpan};
use klew_sas::BlockKind;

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
    fn name(&self) -> &'static str {
        "PROC SORT repeated with the same BY and nothing changed between"
    }
    fn looks_for(&self) -> &'static str {
        "A dataset sorted by the same keys twice with nothing changed in between"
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
        Severity::Info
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
                        // Both line numbers and the keys go on the row. This
                        // card covers every redundant sort in the study, and
                        // the detail used to quote the first one's lines while
                        // the remedy said "Delete the sort at line 37" — about
                        // a card whose second row was a different dataset in a
                        // different program at line 9. A reader following it
                        // deletes the wrong line, which is worse than a card
                        // that says nothing (D035).
                        .labelled(format!(
                            "{} — by `{}`, line {} then line {}",
                            sort.dataset, sort.by, first.line_start, sort.span.line_start
                        ))
                        .detail(
                            "Sorted by the same variables twice with nothing changing the \
                             dataset in between, so the second sort does no work. On a large \
                             dataset that is real run time for nothing.",
                        )
                        .remedy("Delete the second sort of each pair.")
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
