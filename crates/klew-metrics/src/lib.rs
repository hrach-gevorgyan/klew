//! Metric functions over facts and graph.
//!
//! Everything here is arithmetic on what the earlier phases established, so
//! the whole crate is checkable against values computed by hand — and the
//! tests do exactly that, with the working written out beside the assertion.
//!
//! Two things carry more weight than the arithmetic. Duplication detection is
//! calibrated against the fixture projects rather than assumed, because a
//! clone rule that fires on boilerplate headers is worse than no clone rule.
//! And every risk score carries its own breakdown (`DECISIONS.md` D009),
//! including components that could not be measured — those are reported at
//! zero weight rather than as zero risk, because "no file date" is not the
//! same claim as "not stale".

mod assemble;
mod counts;
mod duplication;
mod risk;

pub use assemble::{
    analyse, by_file, modified_seconds, MetricsConfig, ProgramInput, ProjectAnalysis,
};
pub use counts::{
    cyclomatic_complexity, hardcoded_path_spans, hardcoded_paths, line_counts, max_nesting_depth,
    with_header_comment, LineCounts,
};
pub use duplication::{
    duplicated_tokens, find_clones, find_clones_with, similarity, CloneGroup, CloneOccurrence,
    CloneUnit,
};
pub use risk::{score, RiskInputs, RiskThresholds, RiskWeights};
