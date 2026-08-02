use serde::{Deserialize, Serialize};

use crate::ids::FileId;

/// Location of an assertion in source. Every entity, edge, finding and
/// diagnostic carries at least one (see `CONSTRAINTS.md` C5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub file: FileId,
    /// 1-based.
    pub line_start: u32,
    pub line_end: u32,
    /// 1-based byte offset within the line, not a character offset — SAS
    /// sources are handled as bytes and may not be valid UTF-8.
    pub col_start: u32,
    pub col_end: u32,
}
