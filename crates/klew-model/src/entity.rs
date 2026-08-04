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

/// What a program is *for*.
///
/// A study is not a flat list of `.sas` files, and presenting it as one makes
/// the execution order useless: a lead reading "wave 1 contains the macro
/// library, four SDTM programs and the driver" learns nothing. Roles are what
/// let the order be shown the way a study actually runs.
///
/// Inferred, never guessed: where the evidence does not decide, the answer is
/// `Unclassified` and the report says so. Every role can be overridden in
/// `klew.toml`, because conventions differ and a tool that argues with a team
/// about their own layout loses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ProgramRole {
    /// Libraries, options and study constants. Writes no data.
    Setup,
    /// Defines macros and writes no data.
    MacroLibrary,
    /// Runs other programs and produces nothing itself.
    Driver,
    /// Writes a dataset something else reads. The body of the study.
    Production,
    /// Independent double programming: writes to a QC library, runs
    /// `PROC COMPARE`, or matches the study's QC naming convention.
    QC,
    /// Produces a deliverable — a table, listing or figure.
    Output,
    /// Reached by no driver and feeding nothing. A one-off left in the folder.
    Adhoc,
    /// The evidence did not decide. Better than a confident wrong label.
    Unclassified,
}

impl ProgramRole {
    /// For `klew.toml` overrides and for reading back a report.
    pub fn parse(text: &str) -> Option<ProgramRole> {
        match text.trim().to_ascii_lowercase().as_str() {
            "setup" => Some(ProgramRole::Setup),
            "macrolibrary" | "macro_library" | "macros" => Some(ProgramRole::MacroLibrary),
            "driver" => Some(ProgramRole::Driver),
            "production" => Some(ProgramRole::Production),
            "qc" => Some(ProgramRole::QC),
            "output" => Some(ProgramRole::Output),
            "adhoc" | "ad_hoc" => Some(ProgramRole::Adhoc),
            "unclassified" => Some(ProgramRole::Unclassified),
            _ => None,
        }
    }

    /// The label the report shows.
    pub fn label(&self) -> &'static str {
        match self {
            ProgramRole::Setup => "Setup",
            ProgramRole::MacroLibrary => "Macro library",
            ProgramRole::Driver => "Driver",
            ProgramRole::Production => "Production",
            ProgramRole::QC => "QC",
            ProgramRole::Output => "Output",
            ProgramRole::Adhoc => "Ad hoc",
            ProgramRole::Unclassified => "Unclassified",
        }
    }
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
    /// This entity's *identity* was fabricated by Klew, not read from source.
    ///
    /// An unresolvable reference is keyed by where it appears — `&OUT` in two
    /// macros is two nodes, because merging them would draw an edge between
    /// unrelated programs. Necessary for the graph, and not a dataset anyone
    /// has: counting these as datasets put 176 on a page where a lead knows
    /// there are about sixty, and one visibly wrong number makes every other
    /// number on the page suspect.
    ///
    /// Kept in the graph, excluded from counts and from every list a person
    /// reads. They are reported once, as a count, under coverage.
    #[serde(default)]
    pub is_synthetic: bool,
    /// What this program is for. `None` for anything that is not a program.
    #[serde(default)]
    pub role: Option<ProgramRole>,
    /// A macro's parameters as declared: `data=`, `out=`, `by` for a
    /// positional one. Empty for everything that is not a macro.
    ///
    /// Carried because the first question anybody asks about a macro they did
    /// not write is what to pass it, and a count of six answers nothing. Kept
    /// as written rather than parsed further — a default value is part of the
    /// signature and belongs in front of the reader.
    #[serde(default)]
    pub params: Vec<String>,
    /// How many values a format maps. `None` for everything that is not a
    /// format, and for a format Klew saw applied but never defined.
    #[serde(default)]
    pub value_count: Option<u32>,
    /// Which of the four stages a dataset sits in, from its library. `None`
    /// for anything that is not a dataset, and for a library Klew has no
    /// basis for an opinion about.
    ///
    /// On the entity as well as on the chain because the pipeline diagram
    /// needs it for every dataset at once, not only those on a chain — and
    /// deriving it twice, once here and once in the viewer, is how the two
    /// come to disagree.
    #[serde(default)]
    pub stage: Option<crate::DataStage>,
    pub metrics: Option<EntityMetrics>,
}
