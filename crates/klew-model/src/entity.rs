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
    /// A deliverable that leaves SAS: an RTF, PDF, XLSX or CSV written by an
    /// ODS destination, a `PROC EXPORT`, or a study's own output macro.
    ///
    /// The reason this exists: a study's purpose is its tables, listings and
    /// figures. Modelling only datasets meant lineage stopped at the last
    /// scratch dataset before the output — so the graph's right-hand edge was
    /// `WORK.AE_TABLE` and the thing the study exists to produce was invisible.
    Output,
}

/// What kind of file a deliverable is, so the report can group and name them
/// the way the people who own them do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum OutputKind {
    Rtf,
    Pdf,
    Excel,
    Csv,
    Html,
    /// A destination or export Klew recognised without knowing the format.
    Other,
}

impl OutputKind {
    /// Best guess from a file name or an ODS destination keyword.
    pub fn from_hint(hint: &str) -> OutputKind {
        let lower = hint.to_ascii_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or_default();
        match ext {
            "rtf" | "doc" | "docx" => OutputKind::Rtf,
            "pdf" => OutputKind::Pdf,
            "xlsx" | "xls" => OutputKind::Excel,
            "csv" | "txt" | "dat" => OutputKind::Csv,
            "html" | "htm" => OutputKind::Html,
            _ => match lower.as_str() {
                "rtf" => OutputKind::Rtf,
                "pdf" | "printer" => OutputKind::Pdf,
                "excel" | "excelxp" | "tagsets.excelxp" => OutputKind::Excel,
                "csv" | "csvall" | "tagsets.csv" => OutputKind::Csv,
                "html" | "html5" | "chtml" | "phtml" => OutputKind::Html,
                _ => OutputKind::Other,
            },
        }
    }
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
