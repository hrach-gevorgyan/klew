//! Finding the files a run left behind.
//!
//! Names and sizes only — nothing here opens a file. That is the whole budget
//! needed to answer "did this program run", "was its output kept", and "is
//! anything here left over from a program that no longer exists".

use klew_model::{ArtifactKind, RunArtifact};

/// Collects every artifact under the study's log and output folders.
///
/// `paths` is every non-SAS file discovered, project-relative; `layout` says
/// which folders they sit in. Files outside a log or output folder are
/// skipped: a spec spreadsheet in `docs/` is not evidence of a run, and
/// counting it would make every study look like it produced dozens of
/// deliverables it does not have.
///
/// Programs are matched on file stem, the same rule the log reader uses, so a
/// log and its program agree about which one they belong to.
pub fn collect(
    root: &std::path::Path,
    paths: &[String],
    layout: &klew_model::Layout,
    programs: &[String],
) -> Vec<RunArtifact> {
    let mut out = Vec::new();

    for path in paths {
        let area = layout.area(path);
        if !matches!(
            area,
            Some(klew_model::Area::Logs) | Some(klew_model::Area::Output)
        ) {
            continue;
        }

        let Some(kind) = extension(path).and_then(|e| ArtifactKind::from_extension(&e)) else {
            continue;
        };

        let full = root.join(path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let meta = std::fs::metadata(&full).ok();

        out.push(RunArtifact {
            path: path.clone(),
            kind,
            program: matching_program(path, programs),
            bytes: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64),
        });
    }

    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// The program whose name matches this file's stem.
///
/// An output is named for the table it holds, not the program that built it —
/// `t_14_3_1_ae.rtf` never matches `21_tlf_ae_summary.sas` and is not meant
/// to. Only logs and listings are expected to carry the program's name, and
/// they are the only ones a missing match says anything about.
fn matching_program(path: &str, programs: &[String]) -> Option<String> {
    let stem = stem(path)?.to_ascii_lowercase();
    programs
        .iter()
        .find(|program| stem_of(program).map(|s| s.to_ascii_lowercase()) == Some(stem.clone()))
        .cloned()
}

fn stem(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    Some(match name.rsplit_once('.') {
        Some((base, _)) => base.to_string(),
        None => name.to_string(),
    })
}

fn stem_of(path: &str) -> Option<String> {
    stem(path)
}

fn extension(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    name.rsplit_once('.').map(|(_, ext)| ext.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use klew_model::{Area, Layout};

    fn layout() -> Layout {
        Layout::new([
            (Area::Logs, "logs".to_string()),
            (Area::Output, "output".to_string()),
            (Area::Programs, "programs".to_string()),
        ])
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn a_log_is_matched_to_its_program_by_stem() {
        let found = collect(
            std::path::Path::new("."),
            &strings(&["logs/10_adam_adsl.log"]),
            &layout(),
            &strings(&["programs/10_adam_adsl.sas"]),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, ArtifactKind::Log);
        assert_eq!(
            found[0].program.as_deref(),
            Some("programs/10_adam_adsl.sas")
        );
    }

    #[test]
    fn a_log_with_no_program_keeps_its_place_and_says_so() {
        // The rename case. Dropping it would hide the one thing it proves:
        // that something ran here which no longer exists in the code.
        let found = collect(
            std::path::Path::new("."),
            &strings(&["logs/10_adam_adsl_old.log"]),
            &layout(),
            &strings(&["programs/10_adam_adsl.sas"]),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].program, None);
    }

    #[test]
    fn a_file_outside_a_log_or_output_folder_is_not_an_artifact() {
        // A spec spreadsheet in docs/ is not evidence of a run.
        let found = collect(
            std::path::Path::new("."),
            &strings(&["docs/specs.xlsx", "programs/notes.rtf"]),
            &layout(),
            &[],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_file_type_klew_has_no_opinion_about_is_skipped() {
        let found = collect(
            std::path::Path::new("."),
            &strings(&["output/README.md", "logs/.gitkeep"]),
            &layout(),
            &[],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn an_output_is_named_for_its_table_not_its_program() {
        // And so it matches nothing, which is correct rather than orphaned.
        let found = collect(
            std::path::Path::new("."),
            &strings(&["output/t_14_3_1_ae.rtf"]),
            &layout(),
            &strings(&["programs/21_tlf_ae_summary.sas"]),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, ArtifactKind::Output);
        assert_eq!(found[0].program, None);
    }
}
