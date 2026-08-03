//! Recognising deliverables — the files a study actually ships.
//!
//! Two kinds of detection, deliberately kept apart:
//!
//!   - **Universal SAS**: `ods <destination> file=`, and `PROC EXPORT`'s
//!     `outfile=`. These mean the same thing in every organisation, so Klew
//!     recognises them without being told.
//!   - **The study's own wrapper macros**: `%export_rtf(...)` and its
//!     equivalents, which are different everywhere. These are configured, and
//!     Klew stays silent about them until it is. Inventing a deliverable from
//!     any macro with a `file=` argument would be worse than missing one.

use klew_model::OutputKind;

/// A study's own output macro, from `klew.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputMacro {
    /// Uppercased, as SAS macro names are case-insensitive.
    pub name: String,
    /// The keyword argument naming the file. Only a *named* argument is used:
    /// guessing by position would attach the wrong name to a real deliverable.
    pub file_param: String,
    pub kind: OutputKind,
}

/// Extraction settings. Defaults recognise standard SAS and nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtractConfig {
    pub output_macros: Vec<OutputMacro>,
}

impl ExtractConfig {
    pub fn output_macro(&self, name: &str) -> Option<&OutputMacro> {
        self.output_macros
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
    }
}

/// ODS destinations that write a file someone ships.
///
/// `listing` and `output` are excluded on purpose: the first is the log-side
/// destination and the second is `ods output`, which writes a dataset and is
/// handled elsewhere.
const FILE_DESTINATIONS: &[&str] = &[
    "rtf",
    "pdf",
    "html",
    "html5",
    "chtml",
    "phtml",
    "excel",
    "excelxp",
    "csv",
    "csvall",
    "powerpoint",
    "word",
    "printer",
    "ps",
    "pcl",
    "epub",
    "docbook",
    "msoffice2k",
];

pub fn is_file_destination(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    FILE_DESTINATIONS.contains(&lower.as_str())
        || lower.strip_prefix("tagsets.").is_some_and(|rest| {
            FILE_DESTINATIONS.contains(&rest) || rest == "excelxp" || rest == "csv"
        })
}

/// The identity of a deliverable: its file name, without directory, uppercased.
///
/// Directories are dropped so that the same report written to a development
/// root and a production root is one deliverable rather than two — otherwise
/// the lineage fragments exactly where it matters most. Any quoting is stripped
/// first.
pub fn normalize_output(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    name.trim().to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_destination_that_writes_a_file_is_recognised() {
        assert!(is_file_destination("rtf"));
        assert!(is_file_destination("RTF"));
        assert!(is_file_destination("excel"));
        assert!(is_file_destination("tagsets.excelxp"));
    }

    #[test]
    fn the_listing_destination_is_not_a_deliverable() {
        // It is where output goes when nobody asked for a file.
        assert!(!is_file_destination("listing"));
        assert!(!is_file_destination("output"));
    }

    #[test]
    fn the_directory_is_dropped_from_a_deliverables_identity() {
        assert_eq!(normalize_output("\"/prod/out/t_ae.rtf\""), "T_AE.RTF");
        assert_eq!(normalize_output("'C:\\dev\\out\\t_ae.rtf'"), "T_AE.RTF");
        assert_eq!(normalize_output("t_ae_summary"), "T_AE_SUMMARY");
    }

    #[test]
    fn an_output_macro_is_matched_without_regard_to_case() {
        let config = ExtractConfig {
            output_macros: vec![OutputMacro {
                name: "EXPORT_RTF".to_string(),
                file_param: "file".to_string(),
                kind: OutputKind::Rtf,
            }],
        };
        assert!(config.output_macro("export_rtf").is_some());
        assert!(config.output_macro("other").is_none());
    }
}
