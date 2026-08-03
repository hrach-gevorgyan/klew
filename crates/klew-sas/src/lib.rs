//! SAS structural parse and fact extraction.
//!
//! Two passes, deliberately separate (`docs/SAS-PARSING.md`). Pass 1 finds
//! block structure: where macros, data steps and proc steps begin and end, and
//! how they nest. Pass 2 extracts the facts the graph needs — which datasets
//! each step reads and writes, and how confidently each name is known.
//!
//! Use [`parse_project`] rather than [`parse_file`] for anything real. SAS
//! compiles `%include`d text as if it were typed in place, so a program that
//! includes a macro library can call everything that library defines; parsing
//! files one at a time breaks lineage exactly where a macro produced the
//! dataset a reviewer is asking about.
//!
//! Neither pass fails. An unrecognised construct produces a `ParseDiagnostic`
//! and the scan continues, because a broken file is data about the project
//! rather than a failed run. The one thing that must never happen is a
//! reference disappearing without a diagnostic: a lineage graph missing three
//! edges looks authoritative and is wrong.

mod block;
mod extract;
mod facts;
mod outputs;
mod project;
mod structure;
mod symbols;

pub use block::{Block, BlockKind, MacroParam, Terminator};
pub use extract::{parse_file, parse_project, parse_project_with};
pub use facts::{DatasetRef, Fact, ParsedFile};
pub use outputs::{normalize_output, ExtractConfig, OutputMacro};
pub use project::{
    include_matches, include_targets, normalize_path, SourceFile, MAX_INCLUDE_DEPTH,
};
pub use structure::{parse_structure, StructuralParse, MAX_NESTING_DEPTH};
pub use symbols::{normalize_dataset, reference_names};
