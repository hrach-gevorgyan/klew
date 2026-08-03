//! Rules about whether the next person can pick this up.

use klew_lexer::TokenKind;
use klew_model::{Evidence, FindingCategory, RuleId, Severity};
use klew_sas::BlockKind;

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
    rules::risk::first_span_of,
};

/// DOC001 — no header comment in the opening lines.
pub struct MissingHeader;

impl Rule for MissingHeader {
    fn id(&self) -> RuleId {
        RuleId::new("DOC001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Documentation
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let searched = context.thresholds.count("DOC001.header_lines", 20);

        context
            .programs
            .iter()
            .filter(|program| !program.lexed.tokens.is_empty())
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
                    .title(format!("{} has no header comment", program.path))
                    .detail(format!(
                        "No comment appears in the first {searched} lines of {}. A reader \
                         has to infer what it does, what it needs and what it produces.",
                        program.path
                    ))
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
                    .title(format!("%{name} is undocumented"))
                    .detail(format!(
                        "%{name} at {}:{} has no comment explaining what it does or what \
                         its parameters mean. Callers have to read the body to find out.",
                        program.path, block.span.line_start
                    ))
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
    fn category(&self) -> FindingCategory {
        FindingCategory::Documentation
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context
            .thresholds
            .get("DOC003.comment_ratio_threshold", 0.05);
        let min_loc = context.thresholds.count("DOC003.min_loc", 50);

        context
            .programs
            .iter()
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
                        "{} is {:.0}% comments over {} lines",
                        program.path,
                        metrics.comment_ratio * 100.0,
                        metrics.loc
                    ))
                    .detail(format!(
                        "{} runs to {} lines with {:.1}% comment lines, below the {:.1}% \
                         floor. Long and unexplained is the combination that makes a \
                         handover expensive.",
                        program.path,
                        metrics.loc,
                        metrics.comment_ratio * 100.0,
                        threshold * 100.0
                    ))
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
