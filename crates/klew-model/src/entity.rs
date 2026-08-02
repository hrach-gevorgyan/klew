use serde::{Deserialize, Serialize};

use crate::{ids::EntityId, metrics::EntityMetrics, resolution::Resolution, span::SourceSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum EntityKind {
    /// A `.sas` or `.R` file.
    Program,
    /// A `%macro` definition.
    Macro,
    RFunction,
    /// Logical dataset, keyed `LIB.NAME`.
    Dataset,
    /// A libref.
    Library,
    MacroVariable,
    /// A PROC FORMAT catalog entry.
    Format,
    /// An `%include` target outside the project.
    ExternalFile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    pub kind: EntityKind,
    /// Normalized: uppercased for SAS, `LIB.NAME` for datasets. Deduplication
    /// keys on this — get it wrong and the graph fragments.
    pub name: String,
    /// As written in source.
    pub raw_name: String,
    pub resolution: Resolution,
    /// `None` for datasets — they are referenced, not declared.
    pub defined_at: Option<SourceSpan>,
    /// Outside the project boundary.
    pub is_external: bool,
    pub metrics: Option<EntityMetrics>,
}
