//! SAS structural parse and fact extraction.
//!
//! Two passes, deliberately separate (`docs/SAS-PARSING.md`). Pass 1 finds
//! block structure: where macros, data steps and proc steps begin and end, and
//! how they nest. Pass 2 extracts the facts the graph needs — which datasets
//! each step reads and writes, and how confidently each name is known.
//!
//! Neither pass fails. An unrecognised construct produces a `ParseDiagnostic`
//! and the scan continues, because a broken file is data about the project
//! rather than a failed run. The one thing that must never happen is a
//! reference disappearing without a diagnostic: a lineage graph missing three
//! edges looks authoritative and is wrong.

mod block;
mod extract;
mod facts;
mod structure;
mod symbols;

pub use block::{Block, BlockKind, MacroParam, Terminator};
pub use extract::{extract_facts, parse_file};
pub use facts::{DatasetRef, Fact, ParsedFile};
pub use structure::{parse_structure, StructuralParse, MAX_NESTING_DEPTH};
pub use symbols::normalize_dataset;
