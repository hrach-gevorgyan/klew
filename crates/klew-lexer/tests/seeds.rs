//! Replays the committed fuzz seed corpus on stable Rust.
//!
//! `cargo fuzz` needs a nightly toolchain and, on Windows, an ASan runtime on
//! PATH. This test needs neither, so the hardest inputs anyone has found stay
//! covered by an ordinary `cargo test` — including in CI and on a locked-down
//! machine where installing nightly is not an option.

mod common;

use common::{decode_seeds, seed_file};
use klew_lexer::lex;
use klew_model::FileId;

#[test]
fn every_seed_tiles_its_input_exactly() {
    let text = std::fs::read_to_string(seed_file()).expect("read seed corpus");
    let seeds = decode_seeds(&text);

    assert!(
        seeds.len() > 700,
        "expected the full seed corpus, found {}",
        seeds.len()
    );

    for (i, seed) in seeds.iter().enumerate() {
        let result = lex(FileId(0), seed);

        let mut cursor = 0usize;
        for token in &result.tokens {
            assert_eq!(
                token.start as usize, cursor,
                "seed {i}: gap or overlap at token starting {}",
                token.start
            );
            assert!(token.end > token.start, "seed {i}: empty token");
            assert!(
                result.source.is_char_boundary(token.start as usize)
                    && result.source.is_char_boundary(token.end as usize),
                "seed {i}: span splits a UTF-8 character"
            );
            cursor = token.end as usize;
        }
        assert_eq!(
            cursor,
            result.source.len(),
            "seed {i}: tokens do not reach the end of the source"
        );
    }
}

#[test]
fn seed_decoding_handles_every_escape() {
    let cases = [
        ("plain", b"plain".to_vec()),
        (r"a\\b", b"a\\b".to_vec()),
        (r"a\nb", b"a\nb".to_vec()),
        (r"a\rb", b"a\rb".to_vec()),
        (r"a\tb", b"a\tb".to_vec()),
        (r"\x00", vec![0]),
        (r"\xff", vec![0xff]),
        (r"\xFF", vec![0xff]),
        (r"a\x0bb", vec![b'a', 0x0b, b'b']),
        // Malformed escapes are preserved, not dropped.
        (r"a\zb", b"a\\zb".to_vec()),
        (r"a\x", b"a\\x".to_vec()),
        (r"a\xg0", b"a\\xg0".to_vec()),
    ];

    for (input, expected) in cases {
        let decoded = decode_seeds(input);
        assert_eq!(decoded, vec![expected], "decoding {input:?}");
    }
}

#[test]
fn comments_and_blank_lines_are_not_seeds() {
    let decoded = decode_seeds("# a comment\n\nreal\n# another\n");
    assert_eq!(decoded, vec![b"real".to_vec()]);
}

#[test]
fn the_seeds_still_reach_the_constructs_they_were_kept_for() {
    // libFuzzer found these on its own, from the string comparisons in the
    // scanner. If a refactor stops the seeds exercising them, the corpus has
    // gone stale and needs regenerating.
    let text = std::fs::read_to_string(seed_file()).expect("read seed corpus");

    for needle in ["datalines", "datalines4", ";;;;", "&&"] {
        assert!(
            text.contains(needle),
            "seed corpus no longer contains {needle:?}"
        );
    }
}
