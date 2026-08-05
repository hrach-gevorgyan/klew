//! Rules about whether the next person can pick this up.

use klew_lexer::TokenKind;
use klew_model::{Evidence, FindingCategory, RuleId, Severity};
use klew_sas::BlockKind;

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
    rules::risk::first_span_of,
};

/// Whether there is any SAS in this file at all.
///
/// A compiled catalog saved with a .sas extension, or a transfer note that
/// landed in the programs folder, has nothing to document and no header
/// anybody could usefully add. Reporting it asks a person to edit a binary
/// file.
///
/// RUN005 used to catch these and said the right thing — "a .sas file that
/// holds no SAS code". It was removed as folder housekeeping, which left the
/// documentation rules firing on the same files with worse wording.
fn holds_any_sas(program: &crate::context::ProgramView) -> bool {
    !program.parsed.blocks.is_empty()
        || program
            .lexed
            .tokens
            .iter()
            .any(|t| t.kind == klew_lexer::TokenKind::Semicolon)
}

/// DOC001 — no header comment in the opening lines.
pub struct MissingHeader;

impl Rule for MissingHeader {
    fn id(&self) -> RuleId {
        RuleId::new("DOC001")
    }
    fn name(&self) -> &'static str {
        "No header comment in the program"
    }
    fn looks_for(&self) -> &'static str {
        "Programs with no header saying what they do, what they produce, or which part of the plan they come from"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "programs with no header comment"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Documentation
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let searched = context.thresholds.count("DOC001.header_lines", 20);

        context
            .programs
            .iter()
            .filter(|program| !program.lexed.tokens.is_empty())
            .filter(|program| holds_any_sas(program))
            .filter(|program| {
                !program.lexed.tokens.iter().any(|token| {
                    token.span.line_start <= searched
                        && matches!(
                            token.kind,
                            TokenKind::BlockComment { .. }
                                | TokenKind::StatementComment { .. }
                                | TokenKind::MacroComment { .. }
                        )
                })
            })
            .filter_map(|program| {
                let span = first_span_of(context, program.file)?;
                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::MissingHeader {
                            searched_lines: searched,
                        },
                    )
                    .title(format!("{} does not say what it is for", program.path))
                    .labelled(program.path.to_string())
                    .detail(format!(
                        "There is no comment in the first {searched} lines. Anyone opening this \
                         file — including you in a year — has to read the whole thing to work \
                         out what it produces and what it needs to run.",
                    ))
                    .remedy(
                        "Four lines at the top is enough: what it produces, what it reads, \
                         which spec or SAP section it implements, and anything surprising \
                         about how it does it.",
                    )
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}

/// DOC002 — a macro with nothing explaining it.
pub struct UndocumentedMacro;

impl Rule for UndocumentedMacro {
    fn id(&self) -> RuleId {
        RuleId::new("DOC002")
    }
    fn name(&self) -> &'static str {
        "Macro with no header comment"
    }
    fn looks_for(&self) -> &'static str {
        "Macros with nothing written down about what they do or what to pass them"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "undocumented macros"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Documentation
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // A six-line report body inside a documented program does not need a
        // header of its own; requiring one trains people to write empty ones.
        let min_lines = context.thresholds.count("DOC002.min_lines", 15);
        let mut drafts = Vec::new();

        for program in &context.programs {
            let tokens = &program.lexed.tokens;

            for block in macro_blocks(&program.parsed.blocks) {
                let lines = block.span.line_end.saturating_sub(block.span.line_start) + 1;
                if lines < min_lines {
                    continue;
                }
                let BlockKind::MacroDef { name, .. } = &block.kind else {
                    continue;
                };
                let start = block.tokens.start as usize;

                // A comment immediately before the definition, or as the first
                // thing inside it, both count as documenting it.
                let before = tokens[..start.min(tokens.len())]
                    .iter()
                    .rev()
                    .take_while(|t| t.is_trivia())
                    .any(is_comment);

                let inside = tokens
                    .get(start..(block.tokens.end as usize).min(tokens.len()))
                    .map(|body| {
                        body.iter()
                            .skip_while(|t| t.kind != TokenKind::Semicolon)
                            .take(12)
                            .any(is_comment)
                    })
                    .unwrap_or(false);

                if before || inside {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        block.span,
                        Evidence::UndocumentedMacro { name: name.clone() },
                    )
                    .title(format!("%{name} has no comment explaining it"))
                    // The size goes on the row. This card covers every
                    // undocumented macro in the study, so quoting one of
                    // them in the detail states its length of all of them
                    // (D035) — and the size is the whole basis for deciding
                    // which to write up first, which is the one thing a
                    // reader could not see.
                    .labelled(format!("%{name} — {lines} lines"))
                    .detail(
                        "Nothing says what it does or what to pass it, so every caller has to \
                         read the body to find out.",
                    )
                    .remedy(
                        "One line for what it does, and one line per parameter saying what a \
                         valid value looks like.",
                    )
                    .build(),
                );
            }
        }

        drafts
    }
}

fn is_comment(token: &klew_lexer::Token) -> bool {
    matches!(
        token.kind,
        TokenKind::BlockComment { .. }
            | TokenKind::StatementComment { .. }
            | TokenKind::MacroComment { .. }
    )
}

/// DOC003 — thin comments on a program big enough for it to matter.
pub struct LowCommentRatio;

impl Rule for LowCommentRatio {
    fn id(&self) -> RuleId {
        RuleId::new("DOC003")
    }
    fn name(&self) -> &'static str {
        "Long program with almost no comments"
    }
    fn looks_for(&self) -> &'static str {
        "Programs long enough to need explaining that carry almost no comments"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "long programs with almost no comments"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Documentation
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context
            .thresholds
            .get("DOC003.comment_ratio_threshold", 0.05);
        let min_loc = context.thresholds.count("DOC003.min_loc", 50);

        context
            .programs
            .iter()
            .filter(|program| holds_any_sas(program))
            .filter_map(|program| {
                let metrics = context.metrics_of(program.entity)?;
                if metrics.loc < min_loc || metrics.comment_ratio >= threshold {
                    return None;
                }
                let span = first_span_of(context, program.file)?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::LowCommentRatio {
                            ratio: metrics.comment_ratio,
                            threshold,
                            loc: metrics.loc,
                        },
                    )
                    .title(format!(
                        "{} lines of code in {}, almost none of it explained",
                        metrics.loc, program.path
                    ))
                    // The percentage goes on the row: this card covers every
                    // thinly-commented program, and one program's figure is
                    // not true of the rest (D035).
                    .labelled(format!(
                        "{} — {:.0}% comments",
                        program.path,
                        metrics.comment_ratio * 100.0
                    ))
                    .detail(
                        "A long file that never says why it does what it does gets rewritten \
                         rather than changed.",
                    )
                    .remedy(
                        "Not a call to comment every line. Mark the two or three places where \
                         the code does something a reader would not predict from the spec.",
                    )
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}

fn macro_blocks(blocks: &[klew_sas::Block]) -> Vec<&klew_sas::Block> {
    let mut out = Vec::new();
    fn walk<'a>(blocks: &'a [klew_sas::Block], out: &mut Vec<&'a klew_sas::Block>) {
        for block in blocks {
            if matches!(block.kind, BlockKind::MacroDef { .. }) {
                out.push(block);
            }
            walk(&block.children, out);
        }
    }
    walk(blocks, &mut out);
    out
}
