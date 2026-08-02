//! Snapshot tests over the lexer fixtures (`TESTING.md` §2). These are the
//! regression net: any change to tokenization shows up as a diff.
//!
//! Review every diff deliberately. Accepting a snapshot change without reading
//! it is worse than having no snapshot at all, because it converts a silent
//! regression into an approved one.

use std::{fs, path::PathBuf};

use klew_lexer::{lex, LexResult, TokenKind};
use klew_model::FileId;

fn render(result: &LexResult) -> String {
    let mut out = String::new();

    out.push_str(&format!("encoding: {:?}\n", result.encoding));
    if result.truncated {
        out.push_str("truncated: true\n");
    }
    out.push_str(&format!("tokens: {}\n", result.tokens.len()));

    if result.diagnostics.is_empty() {
        out.push_str("diagnostics: none\n");
    } else {
        out.push_str("diagnostics:\n");
        for d in &result.diagnostics {
            let at = match d.span {
                Some(s) => format!("{}:{}", s.line_start, s.col_start),
                None => "file".to_string(),
            };
            out.push_str(&format!("  {at} {:?} — {}\n", d.kind, d.message));
        }
    }

    out.push_str("---\n");
    for token in &result.tokens {
        // Whitespace runs are noise in a snapshot; collapse them to a count.
        if token.kind == TokenKind::Whitespace {
            out.push_str(&format!(
                "{:>4}:{:<3} Whitespace ({} bytes)\n",
                token.span.line_start,
                token.span.col_start,
                token.end - token.start
            ));
            continue;
        }
        out.push_str(&format!(
            "{:>4}:{:<3} {:?} {}\n",
            token.span.line_start,
            token.span.col_start,
            token.kind,
            escape(token.text(&result.source))
        ));
    }
    out
}

fn escape(text: &str) -> String {
    let escaped: String = text
        .chars()
        .map(|c| match c {
            '\n' => "\\n".to_string(),
            '\t' => "\\t".to_string(),
            '\r' => "\\r".to_string(),
            c if (c as u32) < 0x20 => format!("\\x{:02x}", c as u32),
            c => c.to_string(),
        })
        .collect();

    if escaped.chars().count() > 72 {
        let head: String = escaped.chars().take(69).collect();
        format!("{head}...")
    } else {
        escaped
    }
}

fn snapshot(name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lexer")
        .join(format!("{name}.sas"));
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let result = lex(FileId(0), &bytes);
    insta::assert_snapshot!(name, render(&result));
}

#[test]
fn nested_comments() {
    snapshot("nested_comments");
}

#[test]
fn star_comments() {
    snapshot("star_comments");
}

#[test]
fn comment_quote_hazard() {
    snapshot("comment_quote_hazard");
}

#[test]
fn quote_semantics() {
    snapshot("quote_semantics");
}

#[test]
fn unbalanced_quote() {
    snapshot("unbalanced_quote");
}

#[test]
fn macro_tokens() {
    snapshot("macro_tokens");
}

#[test]
fn macro_quoting() {
    snapshot("macro_quoting");
}

#[test]
fn name_literals() {
    snapshot("name_literals");
}

#[test]
fn semicolons_everywhere() {
    snapshot("semicolons_everywhere");
}

#[test]
fn datalines() {
    snapshot("datalines");
}

#[test]
fn datalines_cards() {
    snapshot("datalines_cards");
}

#[test]
fn datalines_cards4() {
    snapshot("datalines_cards4");
}

#[test]
fn mixed_case() {
    snapshot("mixed_case");
}

#[test]
fn latin1() {
    snapshot("latin1");
}

#[test]
fn binary() {
    snapshot("binary");
}

#[test]
fn no_trailing_newline() {
    snapshot("no_trailing_newline");
}
