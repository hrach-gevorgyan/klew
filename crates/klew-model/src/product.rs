//! What the study produces, and what depends on what.
//!
//! These three answer the questions a study lead actually opens the report
//! with, and all three were computable from the graph long before they were
//! reported. They live in `audit.json` rather than only in the viewer because
//! `audit.json` is the contract: a validation document, a tracker, or the next
//! tool along should be able to read "which outputs trace cleanly to raw"
//! without re-implementing the traversal.

use serde::{Deserialize, Serialize};

use crate::{ids::EntityId, resolution::Resolution};

/// Something the study ships, and the chain that produced it.
///
/// Two kinds qualify: a file that leaves SAS — an RTF, a PDF, a transfer CSV —
/// and a dataset in a permanent library that nothing here reads, which is a
/// terminal analysis dataset and just as much a product of the study.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deliverable {
    /// The output file, or the terminal dataset.
    pub entity: EntityId,
    /// The programs that build it, nearest first.
    pub programs: Vec<EntityId>,
    /// Everything upstream, back to the study's input boundary.
    pub chain: Vec<EntityId>,
    /// The least certain resolution anywhere in the chain. A chain is only as
    /// verifiable as its weakest link, so this is the one that decides.
    pub worst_resolution: Resolution,
    /// True when every link resolved. This is the audit answer: "does this
    /// output trace cleanly back to raw data?"
    pub traceable: bool,
}

/// Whether a produced dataset has independent checking.
///
/// In a regulated shop this is often the single most useful view Klew has: not
/// "is the code tidy" but "which of the things we are about to ship has nobody
/// checked".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QcCoverage {
    pub dataset: EntityId,
    /// Programs classified `QC` that read this dataset. Empty means nothing
    /// independently checks it.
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
