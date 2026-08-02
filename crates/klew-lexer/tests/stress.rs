//! Inputs designed to break the lexer by size or shape rather than by syntax.
//! `CONSTRAINTS.md` C4: the parser will meet these on customer machines and
//! must not panic, hang, or grow without bound.
//!
//! These are built in memory rather than committed — a 50 MB fixture in git
//! would punish every clone for one test.

use std::time::Instant;

use klew_lexer::{lex, MAX_TOKENS};
use klew_model::{DiagnosticKind, FileId};

/// Fails the test rather than hanging CI. Generous enough that only a
/// genuinely quadratic scanner trips it.
fn assert_within(seconds: u64, label: &str, started: Instant) {
    let elapsed = started.elapsed();
    assert!(
        elapsed.as_secs() < seconds,
        "{label} took {elapsed:?}, over the {seconds}s budget — likely quadratic"
    );
}

#[test]
fn fifty_megabyte_single_line() {
    // The ROADMAP names this case explicitly. One line, no newline to anchor
    // on, so any per-line buffering or line-scanning shows up immediately.
    let mut source = String::with_capacity(52_000_000);
    source.push_str("data a; x = 0");
    while source.len() < 50 * 1024 * 1024 {
        source.push_str(" + 1");
    }
    source.push_str("; run;");

    let started = Instant::now();
    let result = lex(FileId(0), source.as_bytes());
    assert_within(60, "50MB single line", started);

    assert_eq!(result.source.len(), source.len());
    assert!(!result.tokens.is_empty());

    let covered: usize = result
        .tokens
        .iter()
        .map(|t| (t.end - t.start) as usize)
        .sum();
    let expected = if result.truncated {
        result.tokens.last().map(|t| t.end as usize).unwrap_or(0)
    } else {
        source.len()
    };
    assert_eq!(covered, expected, "tokens must tile the input with no gaps");
}

#[test]
fn token_cap_truncates_instead_of_exhausting_memory() {
    // Each `;` is one token, so this is the cheapest way to blow the cap.
    let source = ";".repeat(MAX_TOKENS + 1_000);

    let started = Instant::now();
    let result = lex(FileId(0), source.as_bytes());
    assert_within(120, "token cap", started);

    assert!(result.truncated);
    assert_eq!(result.tokens.len(), MAX_TOKENS);
    assert!(
        result
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::TokenLimitReached),
        "truncation must be reported, never silent"
    );
}

#[test]
fn deeply_nested_parentheses_do_not_recurse() {
    // The scanner is iterative by design. If anyone ever makes it recursive,
    // this is where the stack overflow shows up.
    let source = format!(
        "%let x = %str({}{});",
        "(".repeat(50_000),
        ")".repeat(50_000)
    );
    let result = lex(FileId(0), source.as_bytes());
    assert!(!result.tokens.is_empty());
}

#[test]
fn a_million_unterminated_quotes() {
    let source = "'".repeat(1_000_000);
    let started = Instant::now();
    let result = lex(FileId(0), source.as_bytes());
    assert_within(30, "unterminated quotes", started);
    assert_eq!(
        result
            .tokens
            .iter()
            .map(|t| (t.end - t.start) as usize)
            .sum::<usize>(),
        source.len()
    );
}

#[test]
fn datalines_that_never_terminates_over_a_large_file() {
    let mut source = String::from("data raw;\n   input x $;\n   datalines;\n");
    for i in 0..200_000 {
        source.push_str(&format!("ABC-001-{i:04} ;\n"));
    }

    let started = Instant::now();
    let result = lex(FileId(0), source.as_bytes());
    assert_within(30, "runaway datalines", started);

    assert!(result
        .diagnostics
        .iter()
        .any(|d| d.kind == DiagnosticKind::MissingStepTerminator));
}

#[test]
fn every_single_byte_value_alone_is_safe() {
    for b in 0u8..=255 {
        let result = lex(FileId(0), &[b]);
        assert_eq!(
            result.tokens.len(),
            1,
            "byte {b:#04x} produced {} tokens",
            result.tokens.len()
        );
        assert_eq!(result.tokens[0].start, 0);
    }
}

#[test]
fn every_byte_pair_is_safe() {
    // 65,536 two-byte inputs: exhaustive coverage of the two-character
    // lookahead the scanner depends on (`/*`, `%*`, `&&`, `''`, `;;`).
    for a in 0u8..=255 {
        for b in 0u8..=255 {
            let result = lex(FileId(0), &[a, b]);
            let covered: usize = result
                .tokens
                .iter()
                .map(|t| (t.end - t.start) as usize)
                .sum();
            assert_eq!(
                covered,
                result.source.len(),
                "bytes {a:#04x} {b:#04x} left bytes uncovered"
            );
        }
    }
}
