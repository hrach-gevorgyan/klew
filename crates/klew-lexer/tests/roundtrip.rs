//! The critical property (`TESTING.md` §3): the token stream reconstructs its
//! input byte-for-byte. Every downstream span depends on it — if this does not
//! hold, nothing else in Klew is trustworthy.
//!
//! Reconstruction is checked against `LexResult::source`, the *decoded* text.
//! For a UTF-8 file that is the file itself; for a Latin-1 file it is the
//! decoded form, and `decode_is_byte_preserving` below pins the decode step
//! separately so the two together cover the raw bytes.

use std::{fs, path::PathBuf};

use klew_lexer::{lex, Encoding};
use klew_model::FileId;
use proptest::prelude::*;

fn fixture_files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut found = Vec::new();
    collect(&root, &mut found);
    assert!(
        found.len() > 90,
        "expected the full fixture corpus, found {}",
        found.len()
    );
    found
}

fn collect(dir: &PathBuf, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "sas") {
            out.push(path);
        }
    }
}

fn assert_roundtrip(source: &str, tokens: &[klew_lexer::Token], label: &str) {
    let mut cursor = 0usize;
    let mut rebuilt = String::with_capacity(source.len());

    for (i, token) in tokens.iter().enumerate() {
        assert_eq!(
            token.start as usize, cursor,
            "{label}: token {i} ({:?}) starts at {} but the previous token ended at {cursor} — \
             a gap or overlap means some bytes belong to no token",
            token.kind, token.start
        );
        assert!(
            token.end > token.start,
            "{label}: token {i} ({:?}) is empty; an empty token means the scanner failed to \
             advance and would loop forever on a longer input",
            token.kind
        );
        rebuilt.push_str(token.text(source));
        cursor = token.end as usize;
    }

    assert_eq!(
        cursor,
        source.len(),
        "{label}: tokens stop at {cursor} but the source is {} bytes — trailing bytes were dropped",
        source.len()
    );
    assert_eq!(
        rebuilt, source,
        "{label}: reconstruction differs from source"
    );
}

#[test]
fn every_fixture_reconstructs_byte_for_byte() {
    for path in fixture_files() {
        let bytes = fs::read(&path).expect("read fixture");
        let result = lex(FileId(0), &bytes);
        let label = path.display().to_string();
        assert_roundtrip(&result.source, &result.tokens, &label);
    }
}

#[test]
fn no_fixture_panics_or_truncates() {
    for path in fixture_files() {
        let bytes = fs::read(&path).expect("read fixture");
        let result = lex(FileId(0), &bytes);
        assert!(
            !result.truncated,
            "{}: hit the token cap, which no hand-written fixture should",
            path.display()
        );
    }
}

#[test]
fn spans_are_within_the_source_and_ordered() {
    for path in fixture_files() {
        let bytes = fs::read(&path).expect("read fixture");
        let result = lex(FileId(0), &bytes);
        let label = path.display();

        for token in &result.tokens {
            assert!(
                (token.end as usize) <= result.source.len(),
                "{label}: span past end of source"
            );
            assert!(
                result.source.is_char_boundary(token.start as usize)
                    && result.source.is_char_boundary(token.end as usize),
                "{label}: span splits a UTF-8 character — slicing it would panic"
            );
            assert!(token.span.line_start >= 1, "{label}: lines are 1-based");
            assert!(token.span.col_start >= 1, "{label}: columns are 1-based");
            assert!(
                token.span.line_end >= token.span.line_start,
                "{label}: span ends before it starts"
            );
        }
    }
}

#[test]
fn line_and_column_agree_with_the_source_text() {
    for path in fixture_files() {
        let bytes = fs::read(&path).expect("read fixture");
        let result = lex(FileId(0), &bytes);
        let label = path.display();

        // Recompute every token's start position independently of the lexer,
        // walking the source once. (Rescanning the prefix per token would be
        // quadratic, and long_line.sas is a megabyte on one line.)
        let bytes = result.source.as_bytes();
        let mut cursor = 0usize;
        let mut line = 1u32;
        let mut line_start = 0usize;

        for token in &result.tokens {
            while cursor < token.start as usize {
                if bytes[cursor] == b'\n' {
                    line += 1;
                    line_start = cursor + 1;
                }
                cursor += 1;
            }
            let col = (token.start as usize - line_start) as u32 + 1;
            assert_eq!(
                (token.span.line_start, token.span.col_start),
                (line, col),
                "{label}: wrong position for {:?} at byte {}",
                token.kind,
                token.start
            );
        }
    }
}

#[test]
fn latin1_file_decodes_and_is_reported() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lexer/latin1.sas");
    let bytes = fs::read(path).expect("read latin1 fixture");
    let result = lex(FileId(0), &bytes);

    assert_eq!(result.encoding, Encoding::Latin1);
    assert!(
        result.source.contains('é') && result.source.contains('°'),
        "0xE9 and 0xB0 must decode to é and °"
    );
    assert_roundtrip(&result.source, &result.tokens, "latin1.sas");
}

#[test]
fn decode_is_byte_preserving_for_latin1() {
    // Latin-1 maps 1:1 onto the first 256 code points, so re-encoding the
    // decoded text must give back the original bytes exactly. This is what
    // lets the roundtrip property above be stated against the decoded source
    // without losing the guarantee about the raw file.
    let bytes: Vec<u8> = (0u8..=255).collect();
    let result = lex(FileId(0), &bytes);
    let reencoded: Vec<u8> = result.source.chars().map(|c| c as u32 as u8).collect();
    assert_eq!(reencoded, bytes);
    assert_roundtrip(&result.source, &result.tokens, "all 256 bytes");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// Arbitrary text, including anything the corpus never thought of.
    #[test]
    fn roundtrip_arbitrary_text(input in ".{0,400}") {
        let result = lex(FileId(0), input.as_bytes());
        prop_assert_eq!(&result.source, &input);
        assert_roundtrip(&result.source, &result.tokens, "proptest");
    }

    /// Arbitrary bytes, which is what a corrupted or binary file actually is.
    #[test]
    fn roundtrip_arbitrary_bytes(input in prop::collection::vec(any::<u8>(), 0..400)) {
        let result = lex(FileId(0), &input);
        assert_roundtrip(&result.source, &result.tokens, "proptest bytes");
    }

    /// Fragments biased toward the constructs that decide statement
    /// boundaries, so the generator spends its time where the bugs are rather
    /// than on random noise that lexes as one Unknown run.
    #[test]
    fn roundtrip_sas_shaped_fragments(
        parts in prop::collection::vec(
            prop::sample::select(vec![
                "data ", "run;", "proc sort ", "quit;", "set a.b;", ";", " ", "\n", "\t",
                "/*", "*/", "/* c */", "* comment ;", "%* macro comment ;",
                "'", "\"", "'a'", "\"b\"", "''", "\"\"", "'it''s'", "\"say \"\"hi\"\"\"",
                "'name'n", "\"name\"n", "&var", "&&var", "&var.", "&lib..ds", "&",
                "%macro m;", "%mend;", "%let x = 1;", "%str(;)", "%nrstr(&x)", "%bquote(a;b)",
                "%", "%(", "datalines;", "cards;", "x", ";;;;", "datalines4;",
                "1", "1.5", "(", ")", ",", "=", "*", "-", "é", "\u{0}",
            ]).prop_map(str::to_owned),
            0..40,
        )
    ) {
        let input = parts.concat();
        let result = lex(FileId(0), input.as_bytes());
        prop_assert_eq!(&result.source, &input);
        assert_roundtrip(&result.source, &result.tokens, "proptest sas");
    }
}
