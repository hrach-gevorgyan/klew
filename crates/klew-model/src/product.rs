//! What the study produces, and what depends on what.
//!
//! These three answer the questions a study lead actually opens the report
//! with, and all three were computable from the graph long before they were
//! reported. They live in `audit.json` rather than only in the viewer because
//! `audit.json` is the contract: a validation document, a tracker, or the next
//! tool along should be able to read "which outputs trace cleanly to raw"
//! without re-implementing the traversal.

use serde::{Deserialize, Serialize};

use crate::{ids::EntityId, resolution::Resolution, span::SourceSpan};

/// Something the study ships, and the chain that produced it.
///
/// Two kinds qualify: a file that leaves SAS — an RTF, a PDF, a transfer CSV —
/// and a dataset in a permanent library that nothing here reads, which is a
/// terminal analysis dataset and just as much a product of the study.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deliverable {
    /// The output file, or a terminal dataset nothing downstream consumes.
    ///
    /// Outputs come first in the list. A terminal dataset is still included:
    /// `ADAM.ADTTE` with no table built on it is either a chain nobody has
    /// had to look at, or a dataset built for nothing, and both are worth a
    /// reader's attention.
    pub output: EntityId,
    /// The programs that build it, nearest first.
    pub programs: Vec<EntityId>,
    /// The path back to the study's inputs: milestones only, ordered, nearest
    /// first.
    ///
    /// `WORK` intermediates, macros and formats are deliberately absent. The
    /// question this answers is "where did these numbers come from", and a
    /// list containing every scratch dataset cannot be read aloud in a
    /// meeting — which is the test it has to pass.
    pub chain: Vec<ChainLink>,
    /// The same path as an ordered list of steps: what went in, what ran,
    /// what came out. This is what the report shows; `chain` is the flat set
    /// it was built from.
    #[serde(default)]
    pub steps: Vec<ChainStep>,
    /// The least certain resolution anywhere in the chain. A chain is only as
    /// verifiable as its weakest link, so this is the one that decides.
    pub worst_resolution: Resolution,
    /// True when every link resolved. This is the audit answer: "does this
    /// output trace cleanly back to raw data?"
    pub traceable: bool,
    /// Where the chain stops, when it stops. The fact of a break is not
    /// actionable on its own — the reader needs the file and line to open.
    #[serde(default)]
    pub break_point: Option<crate::span::SourceSpan>,
}

/// One step in a deliverable's provenance: what went in, what ran, what came
/// out.
///
/// The shape matters more than the contents. A set of every dataset reachable
/// upstream cannot answer "from where, to what, through which program" because
/// that information is not in a set — and that is the question the whole
/// traceability view exists to answer. An ordered list of
/// `inputs → program → output` can, and reads as three or four lines rather
/// than nineteen unordered names (D042).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainStep {
    /// Permanent datasets this program read to produce `output`. `WORK`
    /// intermediates are walked through and never listed: they are how the
    /// study gets from one milestone to the next, not a step a reader needs.
    pub inputs: Vec<EntityId>,
    pub program: EntityId,
    pub output: EntityId,
    /// Set where Klew could not follow one of the inputs. Carried on the step
    /// rather than reported elsewhere, because "the chain breaks" is only
    /// useful if you can see *where* — and the where is this step.
    pub broken: Option<BreakReason>,
}

/// Why a step could not be followed, with enough to go and look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BreakReason {
    /// As written in the code: `&evtsrc`, `&lib..&member`.
    pub raw_text: String,
    pub at: SourceSpan,
    /// One line saying what stopped Klew, in the terms of the code rather than
    /// of the analysis: "set by call symput", not "unresolvable reference".
    pub why: String,
}

/// One step back along a deliverable's provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainLink {
    pub entity: EntityId,
    /// Which of the four stages this dataset belongs to, where its library
    /// says. `None` where Klew has no basis for an opinion — a real answer,
    /// and better than the nearest guess (see [`crate::DataStage`]).
    #[serde(default)]
    pub stage: Option<crate::DataStage>,
    /// The program that produced `entity` from the step before it.
    pub via_program: EntityId,
    /// Steps back from the deliverable, starting at 1.
    ///
    /// Not implied by position: one step can have several sources — `SDTM.LB`
    /// comes from `RAW.LABS` *and* `REF.LAB_UNITS` — and they must render on
    /// one line rather than as two separate hops.
    pub depth: u32,
}

/// Whether a produced dataset has independent checking.
///
/// In a regulated shop this is often the single most useful view Klew has: not
/// "is the code tidy" but "which of the things we are about to ship has nobody
/// checked".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QcCoverage {
    pub dataset: EntityId,
    /// Programs classified `QC` that compare this dataset with a rebuild of
    /// their own. Empty means Klew found nothing that independently checks it.
    pub qc_programs: Vec<EntityId>,
}

/// What breaks if this changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    pub entity: EntityId,
    /// Programs that would have to be re-run.
    pub downstream_programs: Vec<EntityId>,
    /// Deliverables whose numbers could move.
    pub downstream_outputs: Vec<EntityId>,
    /// Datasets that would be rebuilt.
    pub downstream_datasets: Vec<EntityId>,
}

/// A block of code that appears in more than one place.
///
/// Reported as the pair it is, with both line ranges, rather than as a count.
/// "6 blocks of duplicated code" is a category; `m_dateutil.sas:15-36 =
/// m_dates.sas:38-59, 21 lines` is a decision somebody can make in a minute —
/// and when one copy is corrected and the other is not, it is the line ranges
/// that say which two files will start disagreeing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloneGroup {
    pub id: u32,
    /// Where the same block appears, in file order. Always at least two.
    pub occurrences: Vec<SourceSpan>,
    /// Lines in the longest occurrence. Occurrences can differ by a line where
    /// formatting differs, so this is the size to quote.
    pub lines: u32,
}

/// A `PROC COMPARE` this study runs, and how strict it is.
///
/// The options are the finding. A comparison with `criterion=` can pass while
/// the two implementations genuinely disagree, and without `listall` the log
/// summarises rather than showing what differed — so what a reader needs is
/// not "QC ran" but the arguments it ran with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    /// The program running it.
    pub program: EntityId,
    pub base: String,
    pub compare: String,
    /// The options as written: `criterion=1e-8`, `listall`, `method=absolute`.
    /// Empty means a bare `proc compare base= compare=`, which is exact.
    pub options: Vec<String>,
    /// True when nothing in the options loosens the match.
    ///
    /// About what counts as equal, and only that. `id_variables` and
    /// `narrowed` sit beside it rather than folded into it: a reader deciding
    /// whether to trust a check needs to know *which* of the three is in play,
    /// not that something was.
    pub exact: bool,
    /// The variables on the `id` statement. Observations pair by these rather
    /// than by position, so two datasets in a different order can pass.
    #[serde(default)]
    pub id_variables: Vec<String>,
    /// `keep=` and `drop=` per side, as `"base drop=_dsn _seq"`. A variable
    /// that was never compared is a variable nobody validated.
    #[serde(default)]
    pub narrowed: Vec<String>,
    /// Why this comparison cannot show the two implementations agree, in a
    /// fixed order, strictest first: criterion, method, id, keep/drop, no
    /// listall. Empty means a full comparison.
    ///
    /// Every consumer reads this rather than deciding for itself. Two
    /// definitions of "fair" is how the same five comparisons came to be
    /// reported as five on one screen and as one on another.
    #[serde(default)]
    pub unfair_because: Vec<String>,
    pub at: crate::span::SourceSpan,
}

/// How much a QC program resembles the program it checks.
///
/// A check only proves something if the second program was written from
/// scratch. If it was copied from the first, the comparison always passes and
/// proves nothing — so this is the number that says whether the QC is worth
/// anything, and no other tool in this space reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Independence {
    pub qc_program: EntityId,
    pub production_program: EntityId,
    /// 0.0 – 1.0. Jaccard similarity over normalised token shingles, the same
    /// measure QC010 thresholds on.
    pub similarity: f32,
}
