//! The lexer against arbitrary bytes. Requirement (TESTING.md §4): no panic,
//! no hang, no unbounded memory — on any input at all.
//!
//! This checks the byte-for-byte property too, not just absence of a panic. A
//! lexer that quietly drops bytes on a malformed file is a worse failure than
//! one that crashes: the crash is visible, the dropped bytes are not.
//!
//!   cargo +nightly fuzz run fuzz_lexer -- -max_total_time=600
//!
//! Any input that trips an assertion here gets committed to
//! fixtures/lexer/regressions/ as a permanent test case.

#![no_main]

use libfuzzer_sys::fuzz_target;

use klew_lexer::lex;
use klew_model::FileId;

fuzz_target!(|data: &[u8]| {
    let result = lex(FileId(0), data);

    let mut cursor = 0usize;
    for token in &result.tokens {
        assert_eq!(
            token.start as usize, cursor,
            "gap or overlap: token starts at {} after {cursor}",
            token.start
        );
        assert!(token.end > token.start, "empty token would mean no progress");
        assert!(
            result.source.is_char_boundary(token.start as usize)
                && result.source.is_char_boundary(token.end as usize),
            "span splits a UTF-8 character"
        );
        cursor = token.end as usize;
    }

    if !result.truncated {
        assert_eq!(
            cursor,
            result.source.len(),
            "tokens do not reach the end of the source"
        );
    }
});
