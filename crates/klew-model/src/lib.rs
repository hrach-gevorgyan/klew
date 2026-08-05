//! Type definitions only — no logic. This is the vocabulary every other Klew
//! crate speaks and the shape of `audit.json`. See `docs/DATA-MODEL.md`.

mod artifact;
mod diagnostic;
mod edge;
mod entity;
mod finding;
mod ids;
mod layout;
mod metrics;
mod product;
mod resolution;
mod result;
mod span;
mod stage;

pub use artifact::{ArtifactKind, RunArtifact};
pub use diagnostic::{DiagnosticKind, ParseDiagnostic};
pub use edge::{Edge, EdgeKind, StepContext, StepKind};
pub use entity::{Entity, EntityKind, OutputKind, ProgramRole};
pub use finding::{
    Evidence, Finding, FindingCategory, FindingInstance, FindingKind, Review, ReviewEntry,
    ReviewStatus, Severity,
};
pub use ids::{EntityId, FileId, FindingId, RuleId};
pub use layout::{Area, Layout};
pub use metrics::{EntityMetrics, ProjectMetrics, RiskComponent, RiskScore};
pub use product::{
    BreakReason, ChainLink, ChainStep, CloneGroup, Comparison, Deliverable, Impact, Independence,
    QcCoverage,
};
pub use resolution::{Resolution, UnresolvableReason};
pub use result::{
    AuditResult, CheckSummary, ConfigSnapshot, FileEntry, LogEntry, LogLevel, LogSummary,
    ProjectMeta, RunBand, RunOrder, SCHEMA_VERSION,
};
pub use span::SourceSpan;
pub use stage::DataStage;
