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

/// One `OPTIONS` statement setting, as written.
pub struct OptionSetting {
    /// Uppercased option name, without its value.
    pub name: String,
    /// The value, uppercased, or empty for a bare switch like `NODATE`.
    pub value: String,
    pub at: SourceSpan,
}

/// Every global option set anywhere in a program.
///
/// `OPTIONS` is not a step, so these are read from the token stream directly
/// rather than from blocks. A bare `NOTES` and `MISSING=' '` are both settings
/// and both matter — one changes what the log records, the other changes what
/// every table after it prints.
pub fn options_in(program: &ProgramView) -> Vec<OptionSetting> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    let mut i = 0;
    while i < tokens.len() {
        if !tokens[i].text(source).eq_ignore_ascii_case("options")
            || !at_statement_start(tokens, i, source)
        {
            i += 1;
            continue;
        }

        let mut j = i + 1;
        while j < tokens.len() && tokens[j].kind != TokenKind::Semicolon {
            if tokens[j].is_trivia() || tokens[j].kind != TokenKind::Word {
                j += 1;
                continue;
            }
            let name = tokens[j].text(source).to_ascii_uppercase();
            let mut value = String::new();

            // `missing = ' '` — the value may be several tokens away.
            let next = (j + 1..tokens.len()).find(|k| !tokens[*k].is_trivia());
            if let Some(eq) = next {
                if tokens[eq].text(source) == "=" {
                    if let Some(v) = (eq + 1..tokens.len()).find(|k| !tokens[*k].is_trivia()) {
                        value = tokens[v].text(source).to_ascii_uppercase();
                        j = v;
                    }
                }
            }

            out.push(OptionSetting {
                name,
                value,
                at: tokens[j].span,
            });
            j += 1;
        }
        i = j + 1;
    }

    out
}

/// One `PROC COMPARE`, with the options that decide whether it proves
/// anything.
pub struct Compare {
    pub base: String,
    pub compare: String,
    /// `criterion=` if given.
    pub criterion: Option<String>,
    pub has_listall: bool,
    pub has_allobs: bool,
    /// `method=absolute` and similar.
    pub method: Option<String>,
    pub at: SourceSpan,
}

/// Every `PROC COMPARE` step in a program.
pub fn compares_in(program: &ProgramView) -> Vec<Compare> {
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let mut out = Vec::new();

    for block in &program.parsed.blocks {
        let BlockKind::ProcStep { name } = &block.kind else {
            continue;
        };
        if !name.eq_ignore_ascii_case("COMPARE") {
            continue;
        }
        let range = block.tokens.start as usize..(block.tokens.end as usize).min(tokens.len());
        let Some(step) = tokens.get(range) else {
            continue;
        };

        let mut compare = Compare {
            base: String::new(),
            compare: String::new(),
            criterion: None,
            has_listall: false,
            has_allobs: false,
            method: None,
            at: block.span,
        };

        for (i, token) in step.iter().enumerate() {
            if token.is_trivia() {
                continue;
            }
            let text = token.text(source);
            if text.eq_ignore_ascii_case("listall") {
                compare.has_listall = true;
            }
            if text.eq_ignore_ascii_case("allobs") {
                compare.has_allobs = true;
            }
            for (keyword, slot) in [
                ("base", 0usize),
                ("compare", 1),
                ("criterion", 2),
                ("method", 3),
            ] {
                if !text.eq_ignore_ascii_case(keyword) {
                    continue;
                }
                let Some(value) = value_after(step, i, source) else {
                    continue;
                };
                match slot {
                    0 => compare.base = klew_sas::normalize_dataset(&value),
                    1 => compare.compare = klew_sas::normalize_dataset(&value),
                    2 => compare.criterion = Some(value),
                    _ => compare.method = Some(value.to_ascii_uppercase()),
                }
            }
        }

        out.push(compare);
    }

    out
}

/// The value of `keyword=` starting at `index`, joining `lib.name`.
fn value_after(tokens: &[klew_lexer::Token], index: usize, source: &str) -> Option<String> {
    let eq = (index + 1..tokens.len()).find(|k| !tokens[*k].is_trivia())?;
    if tokens[eq].text(source) != "=" {
        return None;
    }
    let start = (eq + 1..tokens.len()).find(|k| !tokens[*k].is_trivia())?;

    let mut value = tokens[start].text(source).to_string();
    if tokens.get(start + 1).map(|t| t.text(source)) == Some(".") {
        if let Some(member) = tokens.get(start + 2) {
            value = format!("{value}.{}", member.text(source));
        }
    }
    Some(value)
}
