//! Bytes to tokens, with spans. No semantics beyond what statement boundaries
//! require — see `docs/SAS-PARSING.md`.
//!
//! The one invariant everything else rests on: **the tokens cover every byte of
//! the decoded source, in order, with no gaps and no overlaps.** Concatenating
//! their text reproduces the input exactly. Every span Klew ever reports is
//! derived from these offsets, so if this breaks, nothing downstream is
//! trustworthy.

mod decode;
mod scanner;
mod token;

pub use token::{Encoding, Quote, Token, TokenKind};

use klew_model::{DiagnosticKind, FileId, ParseDiagnostic};

/// Stops a machine-generated or hostile file from exhausting memory. No
/// hand-written program comes close to this.
pub const MAX_TOKENS: usize = 4_000_000;

#[derive(Debug, Clone)]
pub struct LexResult {
    /// The decoded source. Token offsets index into this, not into the raw
    /// bytes — the two differ only for a Latin-1 file.
    pub source: String,
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<ParseDiagnostic>,
    pub encoding: Encoding,
    /// True if lexing stopped at [`MAX_TOKENS`]. The tokens present are still
    /// valid; the tail of the file was not scanned.
    pub truncated: bool,
}

/// Tokenizes a source file. Never panics and never returns `Err`: a file Klew
/// cannot make sense of is data about the project, not a failed run.
pub fn lex(file: FileId, bytes: &[u8]) -> LexResult {
    let (source, encoding) = decode::decode(bytes);
    let mut result = scanner::scan(file, source, encoding);

    if encoding == Encoding::Latin1 {
        result.diagnostics.insert(
            0,
            ParseDiagnostic {
                file,
                span: None,
                kind: DiagnosticKind::EncodingFallback,
                message: "not valid UTF-8; decoded as Latin-1".to_string(),
            },
        );
    }

    result
}
