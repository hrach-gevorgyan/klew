use serde::{Deserialize, Serialize};

use crate::{ids::FileId, span::SourceSpan};

/// Output, not an error. Diagnostics tell the user how much of their project
/// Klew actually understood.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParseDiagnostic {
    pub file: FileId,
    /// `None` when the problem is the file as a whole (unreadable, encoding).
    pub span: Option<SourceSpan>,
    pub kind: DiagnosticKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DiagnosticKind {
    UnexpectedToken,
    UnterminatedString,
    UnterminatedComment,
    MissingStepTerminator,
    /// File wasn't valid UTF-8; decoded as Latin-1.
    EncodingFallback,
    UnreadableFile,
    RecursionLimitReached,
    /// The file produced more tokens than the cap; lexing stopped early. Guards
    /// against a machine-generated file exhausting memory (`CONSTRAINTS.md` C4).
    TokenLimitReached,
    UnknownConstruct,
}
