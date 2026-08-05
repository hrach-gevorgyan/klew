use serde::{Deserialize, Serialize};

use crate::{ids::EntityId, resolution::Resolution, span::SourceSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum EdgeKind {
    /// Program or macro → macro.
    Calls,
    /// Program → file.
    Includes,
    /// Program → dataset.
    Reads,
    /// Program → dataset.
    Writes,
    /// Program → macro.
    Defines,
    /// Program or macro → macro variable.
    UsesMacroVar,
    /// A format applied in a `FORMAT` statement.
    ///
    /// Its own kind rather than `Reads`: lineage walks reads and writes, and a
    /// format arriving on that walk would put `$SEXF` in the chain between a
    /// table and its raw data, which is not where a reader expects to find it.
    UsesFormat,
    /// Program → library.
    AssignsLibref,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub from: EntityId,
    pub to: EntityId,
    pub kind: EdgeKind,
    pub at: SourceSpan,
    pub resolution: Resolution,
    /// Which data/proc step produced this edge. Lets the report say "read at
    /// line 42, inside the PROC SORT at line 40".
    pub context: Option<StepContext>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepContext {
    pub step_kind: StepKind,
    pub step_span: SourceSpan,
    /// The macro this step was reached through, where it was reached through
    /// one.
    ///
    /// Facts from an included macro body belong to the *including program* —
    /// running the program is what causes the write, so the lineage is right.
    /// What was missing is how. The extractor built a `MacroBody` context when
    /// it expanded a macro and then discarded it as soon as the walk reached
    /// the DATA step inside, which built its own context from scratch, so
    /// every write looked like the program's own.
    ///
    /// That silently disabled things. A driver is recognised by including
    /// several programs and writing no data itself; a driver that called one
    /// macro appeared to write data and so was not a driver, which took
    /// DEAD004 and the run-order card with it.
    #[serde(default)]
    pub via_macro: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum StepKind {
    DataStep,
    /// PROC name, normalized uppercase. Unknown procs are recorded by name and
    /// extract nothing (see `CONSTRAINTS.md` C8).
    Proc(String),
    MacroBody,
}
