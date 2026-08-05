//! What a run left behind.
//!
//! Klew reads source. These are the files *around* the source — the logs a run
//! wrote and the outputs it produced — and they answer a question the code
//! cannot: did this actually run, and is the evidence still here?
//!
//! Only names and sizes are read, never contents (logs excepted, which have
//! their own scan). A study that cannot show a log for a program cannot show
//! that the program ran, whatever the code says.

use serde::{Deserialize, Serialize};

/// What kind of file a run left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ArtifactKind {
    /// A `.log`.
    Log,
    /// A `.lst`: the listing SAS writes for procedure output. For a QC
    /// program this is where `PROC COMPARE` prints what differed, and without
    /// it the comparison's result exists nowhere a reviewer can read.
    Listing,
    /// A deliverable: `.rtf`, `.pdf`, `.xpt`, `.png`, `.csv`, and the rest.
    Output,
}

impl ArtifactKind {
    /// The word to use in a report.
    pub fn label(self) -> &'static str {
        match self {
            ArtifactKind::Log => "log",
            ArtifactKind::Listing => "listing",
            ArtifactKind::Output => "output",
        }
    }

    /// The kind a file extension implies, or `None` for one Klew has no
    /// opinion about.
    pub fn from_extension(extension: &str) -> Option<ArtifactKind> {
        match extension.to_ascii_lowercase().as_str() {
            "log" => Some(ArtifactKind::Log),
            "lst" => Some(ArtifactKind::Listing),
            // `xml` is here for define.xml, which is a required deliverable in
            // a CDISC submission and was invisible without it — not an
            // artifact at all, so RUN004 could not report a zero-byte one, and
            // an empty define.xml looks exactly like a success to anyone
            // checking the file is there.
            //
            // `txt` is deliberately absent. Some shops do ship tables as text,
            // but an output folder also collects readme and transfer notes,
            // and a zero-byte one of those would be a false Critical — the
            // badge that has to stay trustworthy above all the others.
            "rtf" | "pdf" | "xpt" | "png" | "jpg" | "jpeg" | "csv" | "xlsx" | "html" | "docx"
            | "xml" | "sas7bdat" => Some(ArtifactKind::Output),
            _ => None,
        }
    }
}

/// One file a run left behind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunArtifact {
    /// Project-relative, forward slashes.
    pub path: String,
    pub kind: ArtifactKind,
    /// The program this belongs to, matched on the file stem. `None` means no
    /// program has that name — which is the finding, not a reason to drop it.
    pub program: Option<String>,
    /// Size on disk. Zero is the one size worth reporting on its own: a file
    /// that exists and holds nothing is the shape a failed step leaves, and it
    /// looks exactly like a success to anyone checking that the file is there.
    pub bytes: u64,
    /// Unix seconds, where the filesystem said.
    #[serde(default)]
    pub modified: Option<i64>,
}

impl RunArtifact {
    pub fn is_empty(&self) -> bool {
        self.bytes == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_map_to_the_kind_they_imply() {
        assert_eq!(ArtifactKind::from_extension("log"), Some(ArtifactKind::Log));
        assert_eq!(
            ArtifactKind::from_extension("LST"),
            Some(ArtifactKind::Listing)
        );
        assert_eq!(
            ArtifactKind::from_extension("rtf"),
            Some(ArtifactKind::Output)
        );
        assert_eq!(
            ArtifactKind::from_extension("xpt"),
            Some(ArtifactKind::Output)
        );
    }

    #[test]
    fn a_file_klew_has_no_opinion_about_is_not_an_artifact() {
        // README.md, define.xml, a spreadsheet of specs. Reporting those as
        // missing outputs would fire on every study.
        assert_eq!(ArtifactKind::from_extension("md"), None);
        assert_eq!(ArtifactKind::from_extension("sas"), None);
        assert_eq!(ArtifactKind::from_extension(""), None);
    }

    #[test]
    fn emptiness_is_zero_bytes_and_nothing_softer() {
        // Deliberately not "small". A one-line log is a real log, and a
        // threshold on size would report every short one on every study.
        let artifact = |bytes| RunArtifact {
            path: "logs/x.log".to_string(),
            kind: ArtifactKind::Log,
            program: None,
            bytes,
            modified: None,
        };
        assert!(artifact(0).is_empty());
        assert!(!artifact(1).is_empty());
    }
}
