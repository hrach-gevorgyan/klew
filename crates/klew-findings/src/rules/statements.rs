//! Reading statements back out of the token stream.
//!
//! Klew does not build an AST (D003), so a rule that needs the *shape* of a
//! statement rather than the facts extracted from it reads the tokens here.
//! Kept in one place so two rules asking the same question get the same
//! answer.

use klew_lexer::TokenKind;
use klew_model::SourceSpan;
use klew_sas::BlockKind;

use crate::context::ProgramView;

/// One `MERGE` statement, as written.
pub struct Merge {
    /// The datasets being merged, in source order.
    pub datasets: Vec<String>,
    /// How many of them carry `IN=`.
    pub in_count: usize,
    /// Whether the data step containing it has a `BY`.
    pub has_by: bool,
    pub at: SourceSpan,
}

/// Every `MERGE` in a program, with enough of its shape to judge it.
///
/// `BY` is looked for across the whole data step rather than adjacent to the
/// merge, because that is where SAS looks: the statements may be separated by
/// others and it still applies.
pub fn merges_in(program: &ProgramView) -> Vec<Merge> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        if block.kind != BlockKind::DataStep {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range.clone()) else {
            continue;
        };

        let has_by = step.iter().enumerate().any(|(i, t)| {
            t.text(source).eq_ignore_ascii_case("by") && at_statement_start(step, i, source)
        });

        let mut i = 0;
        while i < step.len() {
            if !step[i].text(source).eq_ignore_ascii_case("merge")
                || !at_statement_start(step, i, source)
            {
                i += 1;
                continue;
            }

            let mut datasets: Vec<String> = Vec::new();
            let mut in_count = 0;
            let mut j = i + 1;
            let mut depth = 0usize;

            while j < step.len() && step[j].kind != TokenKind::Semicolon {
                let text = step[j].text(source);
                if text == "(" {
                    depth += 1;
                    // A dataset option list. `in=` inside it names the flag
                    // that says which side a record came from.
                    let mut k = j + 1;
                    let mut nested = 1usize;
                    while k < step.len() && nested > 0 {
                        let inner = step[k].text(source);
                        if inner == "(" {
                            nested += 1;
                        } else if inner == ")" {
                            nested -= 1;
                        } else if inner.eq_ignore_ascii_case("in") {
                            in_count += 1;
                        }
                        k += 1;
                    }
                } else if text == ")" {
                    depth = depth.saturating_sub(1);
                } else if depth == 0 && step[j].kind == TokenKind::Word {
                    // `lib.name` arrives as three tokens.
                    let mut name = text.to_string();
                    if step.get(j + 1).map(|t| t.text(source)) == Some(".") {
                        if let Some(member) = step.get(j + 2) {
                            name = format!("{name}.{}", member.text(source));
                            j += 2;
                        }
                    }
                    datasets.push(klew_sas::normalize_dataset(&name));
                }
                j += 1;
            }

            if !datasets.is_empty() {
                out.push(Merge {
                    datasets,
                    in_count,
                    has_by,
                    at: step[i].span,
                });
            }
            i = j + 1;
        }
    }

    out
}

/// Whether the token at `index` begins a statement.
///
/// Only a semicolon ends one, and the first significant token of the step
/// begins one. Without this, the `merge` in `if merge_flag = 1` would be read
/// as a MERGE statement.
fn at_statement_start(tokens: &[klew_lexer::Token], index: usize, source: &str) -> bool {
    let mut i = index;
    while i > 0 {
        i -= 1;
        if tokens[i].is_trivia() {
            continue;
        }
        return tokens[i].kind == TokenKind::Semicolon;
    }
    let _ = source;
    true
}
