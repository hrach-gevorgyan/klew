//! The rule registry: facts, graph and metrics become findings.
//!
//! Two things hold for every rule, enforced by the framework rather than
//! trusted to each one. Every finding carries a `SourceSpan`, because a
//! finding a reviewer cannot open is not evidence (`CONSTRAINTS.md` C5). And
//! every `detail` string is a template over structured evidence, so the same
//! project always produces the same words — no free prose, nothing generated.
//!
//! Adding a check means adding a `Rule`. Nothing else changes.

mod context;
pub mod evidence;
mod registry;
mod rule;
mod rules;

pub use context::{AnalysisContext, ProgramView, Thresholds};
pub use evidence::{comparisons, independence};
pub use registry::{
    all_rules, count_by_category, count_by_severity, evaluate, evaluate_with_checks,
};
pub use rule::{Draft, DraftBuilder, Rule};
