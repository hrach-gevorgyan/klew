//! The parser against arbitrary bytes. Requirement (TESTING.md §4): no panic,
//! no hang, no unbounded memory — on any input at all.
//!
//! Runs both passes on top of the lexer's own output: a byte sequence that
//! survives lexing intact but breaks structural or fact extraction — an
//! unterminated %macro, nesting past MAX_NESTING_DEPTH, a malformed include —
//! is what this is looking for. The lexer's own property (byte-for-byte
//! roundtrip) is fuzz_lexer's job, not this one's.
//!
//!   cargo +nightly fuzz run fuzz_parser -- -max_total_time=600
//!
//! Any input that trips this gets committed to fixtures/parser/regressions/
//! as a permanent test case.

#![no_main]

use libfuzzer_sys::fuzz_target;

use klew_lexer::lex;
use klew_model::FileId;
use klew_sas::parse_file;

fuzz_target!(|data: &[u8]| {
    let lexed = lex(FileId(0), data);
    let _ = parse_file(FileId(0), &lexed);
});
