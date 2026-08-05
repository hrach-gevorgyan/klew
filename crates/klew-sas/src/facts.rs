//! The output of pass 2, and the contract between parsing and everything
//! downstream. `ARCHITECTURE.md` calls `ParsedFile` the most important boundary
//! in the system: freeze its shape before the graph builder exists, or the two
//! co-evolve into a tangle.

use klew_model::{ParseDiagnostic, Resolution, SourceSpan, StepContext};

use crate::block::Block;

/// A dataset as it was referenced, carrying both what was written and how
/// confidently Klew knows what it means.
#[derive(Debug, Clone, PartialEq)]
pub struct DatasetRef {
    /// Normalized `LIB.NAME`, uppercased. A bare name is in `WORK`.
    /// For an unresolvable reference this is the best available approximation
    /// and must not be trusted without consulting `resolution`.
    pub name: String,
    /// Exactly as written in the source, including any `&` references.
    pub raw: String,
    pub resolution: Resolution,
}

impl DatasetRef {
    /// True when the name is known well enough to be an edge a reviewer can
    /// verify. `resolution_coverage` in the report is the share of references
    /// for which this holds.
    pub fn is_verifiable(&self) -> bool {
        matches!(
            self.resolution,
            Resolution::Literal | Resolution::ResolvedMacroVar { .. }
        )
    }
}

/// One extracted fact. Deliberately narrow: only what the graph, the metrics
/// and the rules actually consume (`DECISIONS.md` D003).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Fact {
    /// A dataset this step reads.
    Reads {
        dataset: DatasetRef,
        at: SourceSpan,
        context: StepContext,
    },
    /// A dataset this step writes.
    Writes {
        dataset: DatasetRef,
        at: SourceSpan,
        context: StepContext,
    },
    /// `%macro NAME(...)` — a definition, not a call.
    DefinesMacro {
        name: String,
        /// The parameters as declared. Carried whole rather than counted: a
        /// reader asking "what do I pass this?" needs the names, and the
        /// count alone answered a question nobody had.
        params: Vec<crate::block::MacroParam>,
        at: SourceSpan,
    },
    /// `%name(...)` — a call to a macro, wherever it is defined.
    CallsMacro { name: String, at: SourceSpan },
    /// `%include "path";`
    Includes {
        target: String,
        raw: String,
        at: SourceSpan,
        resolution: Resolution,
    },
    /// `libname LIBREF "path";`
    AssignsLibref {
        libref: String,
        path: String,
        at: SourceSpan,
        resolution: Resolution,
    },
    /// `%let NAME = value;` or an assignment via `call symput`.
    AssignsMacroVar {
        name: String,
        at: SourceSpan,
        resolution: Resolution,
    },
    /// `&name` used anywhere its value could matter.
    UsesMacroVar {
        name: String,
        at: SourceSpan,
        resolution: Resolution,
    },
    /// A format defined by `proc format`.
    DefinesFormat {
        name: String,
        /// How many values the entry maps, counted as `=` signs in the
        /// statement. A proxy, and an honest one: `1 - 5 = 'Low'` is one
        /// mapping and reads as one.
        ///
        /// Carried because two definitions of one format differing in size is
        /// the fact that makes FMT001 worth acting on -- `$AGEGRP` with six
        /// values in one file and five in another is a real difference, and
        /// the count is what shows it without opening both.
        value_count: u32,
        /// A hash of the value list itself, with spacing and case normalised.
        ///
        /// `value_count` alone cannot tell `"M" = "Male"` from `"M" = "M"`, and
        /// that is the pair worth catching: two definitions of one format, the
        /// same size, and a table built with each says something different.
        /// FMT001 reports a name only where the definitions actually disagree,
        /// so it needs the contents rather than a measure of them.
        content: u64,
        at: SourceSpan,
    },
    /// A format applied in a `FORMAT` statement.
    ///
    /// Only user-defined names: SAS ships hundreds of formats, and reporting
    /// `best.` or `yymmdd10.` as an external dependency would bury the one
    /// case that matters — a study-specific format defined in a catalog
    /// nobody versioned.
    UsesFormat { name: String, at: SourceSpan },
    /// A deliverable leaving SAS: an ODS destination with a `file=`, a
    /// `PROC EXPORT`, or a configured output macro.
    ///
    /// The study's actual product. Without this, lineage ends at the last
    /// scratch dataset and the tables the study exists to produce never appear.
    ProducesOutput {
        /// Normalized identity: the file name without its directory,
        /// uppercased. Two programs writing the same report to different roots
        /// produce one deliverable, not two.
        name: String,
        /// Exactly as written.
        raw: String,
        kind: klew_model::OutputKind,
        at: SourceSpan,
        resolution: Resolution,
    },
}

impl Fact {
    pub fn span(&self) -> SourceSpan {
        match self {
            Fact::Reads { at, .. }
            | Fact::Writes { at, .. }
            | Fact::DefinesMacro { at, .. }
            | Fact::CallsMacro { at, .. }
            | Fact::Includes { at, .. }
            | Fact::AssignsLibref { at, .. }
            | Fact::AssignsMacroVar { at, .. }
            | Fact::UsesMacroVar { at, .. }
            | Fact::DefinesFormat { at, .. }
            | Fact::UsesFormat { at, .. }
            | Fact::ProducesOutput { at, .. } => *at,
        }
    }

    pub fn dataset(&self) -> Option<&DatasetRef> {
        match self {
            Fact::Reads { dataset, .. } | Fact::Writes { dataset, .. } => Some(dataset),
            _ => None,
        }
    }
}

/// Everything Klew learned from one file. The graph builder consumes this and
/// nothing else, which is what lets it be tested against hand-written facts
/// without running the parser at all.
#[derive(Debug, Clone)]
pub struct ParsedFile {
    pub file: klew_model::FileId,
    pub blocks: Vec<Block>,
    pub facts: Vec<Fact>,
    pub diagnostics: Vec<ParseDiagnostic>,
}

impl ParsedFile {
    pub fn reads(&self) -> impl Iterator<Item = &DatasetRef> {
        self.facts.iter().filter_map(|f| match f {
            Fact::Reads { dataset, .. } => Some(dataset),
            _ => None,
        })
    }

    pub fn writes(&self) -> impl Iterator<Item = &DatasetRef> {
        self.facts.iter().filter_map(|f| match f {
            Fact::Writes { dataset, .. } => Some(dataset),
            _ => None,
        })
    }

    /// Share of dataset references that are `Literal` or `ResolvedMacroVar`.
    /// Returns `None` when there are no references to measure, which is not
    /// the same as 0% and must not be reported as such.
    pub fn resolution_coverage(&self) -> Option<f32> {
        let refs: Vec<&DatasetRef> = self.facts.iter().filter_map(|f| f.dataset()).collect();
        if refs.is_empty() {
            return None;
        }
        let verifiable = refs.iter().filter(|r| r.is_verifiable()).count();
        Some(verifiable as f32 / refs.len() as f32)
    }
}
