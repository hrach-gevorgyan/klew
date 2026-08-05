//! A SAS constant carries its suffix, and the suffix is part of the literal.
//!
//! ```sas
//! where astdt between '01JAN2023'd and '31DEC2023'd;
//! flag  = '0A'x;
//! start = '08:00:00't;
//! stamp = '01JAN2024:00:00:00'dt;
//! ```
//!
//! All four were lexed as a string followed by a separate word — `'0A'` then
//! `x`. The name-literal form `'my var'n` was already absorbed, so the code
//! path existed and only that one suffix used it.
//!
//! No wrong fact came out of it: the four cases above were checked against the
//! extractor and the lineage, formats and diagnostics were all correct. It is
//! a stray token rather than a broken answer. But a bare `d` sitting in the
//! stream where a date constant was written is a trap for any rule that reads
//! words near an expression, and the date form appears in every study that
//! subsets a period — which is most of them.
//!
//! The edge-case suite covers the apostrophe in a comment, doubled quotes,
//! name literals, macro quoting, datalines and the statement-comment
//! semicolon. This was the one hazard it did not name.

use klew_lexer::{lex, TokenKind};
use klew_model::FileId;

/// Every non-trivia token's text, so a suffix left behind shows up as an extra
/// entry rather than having to be inferred.
fn texts(source: &str) -> Vec<String> {
    let lexed = lex(FileId(0), source.as_bytes());
    lexed
        .tokens
        .iter()
        .filter(|t| !t.is_trivia())
        .map(|t| t.text(&lexed.source).to_string())
        .collect()
}

fn is_string(source: &str, index: usize) -> bool {
    let lexed = lex(FileId(0), source.as_bytes());
    lexed
        .tokens
        .iter()
        .filter(|t| !t.is_trivia())
        .nth(index)
        .is_some_and(|t| matches!(t.kind, TokenKind::Str { .. }))
}

#[test]
fn a_date_constant_is_one_token() {
    let source = "x = '01JAN2023'd;";
    assert_eq!(texts(source), vec!["x", "=", "'01JAN2023'd", ";"]);
    assert!(is_string(source, 2));
}

#[test]
fn a_datetime_constant_keeps_both_suffix_letters() {
    let source = "x = '01JAN2024:00:00:00'dt;";
    assert_eq!(texts(source), vec!["x", "=", "'01JAN2024:00:00:00'dt", ";"]);
}

#[test]
fn hex_time_and_bit_constants_too() {
    assert_eq!(texts("x = '0A'x;"), vec!["x", "=", "'0A'x", ";"]);
    assert_eq!(
        texts("x = '08:00:00't;"),
        vec!["x", "=", "'08:00:00't", ";"]
    );
    assert_eq!(texts("x = '1010'b;"), vec!["x", "=", "'1010'b", ";"]);
}

#[test]
fn a_name_literal_is_still_a_name_and_not_a_string() {
    let source = "'my var'n = 1;";
    assert_eq!(texts(source), vec!["'my var'n", "=", "1", ";"]);
    assert!(!is_string(source, 0), "a name literal is an identifier");
}

#[test]
fn a_letter_that_starts_a_word_is_not_a_suffix() {
    // `'text' data` — the `data` is the next statement, not a suffix. Only a
    // single suffix letter followed by something that cannot continue an
    // identifier counts.
    assert_eq!(
        texts("put 'done'; data b;"),
        vec!["put", "'done'", ";", "data", "b", ";"]
    );
}

#[test]
fn a_string_followed_by_a_variable_named_d_is_not_absorbed() {
    // `'a' || d` — the d is a variable, and there is an operator between.
    //
    // The concatenation operator lexes as two `|` tokens rather than one
    // `||`. That is how this lexer has always treated it and it costs
    // nothing: Klew reads statements, never expressions, so no rule asks
    // what an operator is. Written out here because the expectation is
    // surprising the first time it is met.
    assert_eq!(
        texts("x = 'a' || d;"),
        vec!["x", "=", "'a'", "|", "|", "d", ";"]
    );
}

#[test]
fn double_quoted_constants_work_the_same_way() {
    assert_eq!(
        texts("x = \"01JAN2023\"d;"),
        vec!["x", "=", "\"01JAN2023\"d", ";"]
    );
}

#[test]
fn the_bytes_still_reconstruct_exactly() {
    // The property everything downstream rests on.
    for source in [
        "x = '01JAN2023'd;",
        "x = '0A'x;",
        "x = '01JAN2024:00:00:00'dt;",
        "'my var'n = 1;",
        "put 'done'; data b;",
    ] {
        let lexed = lex(FileId(0), source.as_bytes());
        let rebuilt: String = lexed.tokens.iter().map(|t| t.text(&lexed.source)).collect();
        assert_eq!(rebuilt, source);
    }
}
