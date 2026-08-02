//! SAS structural parse and fact extraction.
//!
//! Two passes, deliberately separate (`docs/SAS-PARSING.md`). Pass 1 — here —
//! finds block structure and nothing else: where macros, data steps and proc
//! steps begin and end, and how they nest. Pass 2 extracts the facts the graph
//! needs and is Phase 3.
//!
//! Nothing in pass 1 fails. An unrecognised construct produces a
//! `ParseDiagnostic` and the scan continues from the next statement boundary,
//! because a broken file is data about the project rather than a failed run.

mod block;
mod structure;

pub use block::{Block, BlockKind, MacroParam, Terminator};
pub use structure::{parse_structure, StructuralParse, MAX_NESTING_DEPTH};
