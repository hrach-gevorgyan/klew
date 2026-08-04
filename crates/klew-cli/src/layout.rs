//! Working out a study's folder structure when it has not been configured.
//!
//! Every organisation nests differently, so this guesses — and a guess that is
//! silently wrong is worse than no guess at all. Two things keep it honest:
//!
//! * only names this file lists are recognised, so an unrecognised folder is
//!   left unclassified rather than assigned to whatever fits best;
//! * the detected layout is reported, so the first thing a reader sees is
//!   Klew's reading of their structure and whether it matches.
//!
//! Configuration always wins. `[layout]` in `klew.toml` replaces detection
//! outright rather than adding to it: a team that has written the structure
//! down has said what it is, and merging a guess into that would produce a
//! layout nobody wrote.

use std::collections::BTreeSet;

use klew_model::{Area, Layout};

/// Folder names that mean an area, lower-cased and stripped of any leading
/// ordering prefix (`01_`, `1-`).
///
/// Deliberately short. Every name here was chosen because it means the same
/// thing across organisations; anything ambiguous is left out and configured.
const NAMES: &[(&str, Area)] = &[
    ("setup", Area::Setup),
    ("init", Area::Setup),
    ("config", Area::Setup),
    ("autoexec", Area::Setup),
    ("macro", Area::Macros),
    ("macros", Area::Macros),
    ("autocall", Area::Macros),
    ("sasautos", Area::Macros),
    ("utils", Area::Macros),
    ("utilities", Area::Macros),
    ("qc", Area::Qc),
    ("qa", Area::Qc),
    ("val", Area::Qc),
    ("validation", Area::Qc),
    ("verification", Area::Qc),
    ("pgm", Area::Programs),
    ("pgms", Area::Programs),
    ("program", Area::Programs),
    ("programs", Area::Programs),
    ("prod", Area::Programs),
    ("production", Area::Programs),
    ("analysis", Area::Programs),
    ("derive", Area::Programs),
    ("sdtm", Area::Programs),
    ("adam", Area::Programs),
    // Ambiguous by name and decided by contents: a `tlf` folder is either
    // where the tables are written or where they land, and only what is in it
    // says which. Listed under both areas on purpose.
    ("tlf", Area::Programs),
    ("tlf", Area::Output),
    ("tfl", Area::Programs),
    ("tfl", Area::Output),
    ("output", Area::Output),
    ("outputs", Area::Output),
    ("listing", Area::Output),
    ("listings", Area::Output),
    ("report", Area::Output),
    ("reports", Area::Output),
    ("result", Area::Output),
    ("results", Area::Output),
    ("log", Area::Logs),
    ("logs", Area::Logs),
];

/// The layout a run should use: what was configured, or what can be detected.
///
/// Configuration is never merged with detection. A team that wrote `[layout]`
/// has said what their structure is, and adding guessed folders to it would
/// produce a layout nobody wrote and nobody could predict.
pub fn resolve(configured: &Layout, sas_paths: &[String], other_paths: &[String]) -> Layout {
    if configured.is_empty() {
        detect(sas_paths, other_paths)
    } else {
        configured.clone()
    }
}

/// Guesses the layout from the paths a project contains.
///
/// `sas_paths` are the `.sas` files; `other_paths` is everything else that was
/// seen. Both are project-relative with forward slashes.
///
/// The two lists are what makes `tlf` decidable. A `tlf` folder holding
/// programs is where the tables are *written*; a `tlf` folder holding RTFs is
/// where they *land*. The name is identical and only the contents tell them
/// apart, so a detector given only the SAS files would have to pick one and be
/// wrong half the time.
pub fn detect(sas_paths: &[String], other_paths: &[String]) -> Layout {
    let code_dirs = directories(sas_paths);
    let other_dirs = directories(other_paths);

    let mut entries: Vec<(Area, String)> = Vec::new();

    for dir in code_dirs.iter().chain(other_dirs.iter()) {
        let holds_code = code_dirs.contains(dir);

        // A name that means a code area is only believed where code lives, and
        // the same for output and logs. This is the whole reason detection
        // takes both lists, and it is what decides `tlf`.
        let Some(area) = areas_of(dir)
            .into_iter()
            .find(|area| area.holds_code() == holds_code)
        else {
            continue;
        };
        entries.push((area, dir.clone()));
    }

    Layout::new(entries)
}

/// Every directory holding at least one of these files, deduplicated.
///
/// Only the immediate parent counts. A file in `pgm/adam` says `pgm/adam` is a
/// program folder; it says nothing about `pgm`, which may hold nothing but
/// other folders and should not be classified on its children's behalf.
fn directories(paths: &[String]) -> BTreeSet<String> {
    paths
        .iter()
        .filter_map(|path| path.rsplit_once('/'))
        .map(|(dir, _)| dir.to_string())
        .collect()
}

/// The areas a directory path could mean, read from its last component.
///
/// The last component, not the whole path: in `pgm/adam` the meaningful word
/// is `adam`. Where the last component says nothing the parent is tried, so
/// `pgm/01` still resolves through `pgm`.
///
/// More than one answer means the name is ambiguous — see `tlf` in [`NAMES`].
/// The caller picks by contents. An empty result means no folder name in the
/// path was recognised, which stays unclassified.
fn areas_of(dir: &str) -> Vec<Area> {
    for component in dir.rsplit('/') {
        let name = strip_ordering(&component.to_ascii_lowercase());
        let areas: Vec<Area> = NAMES
            .iter()
            .filter(|(candidate, _)| *candidate == name)
            .map(|(_, area)| *area)
            .collect();
        if !areas.is_empty() {
            return areas;
        }
    }
    Vec::new()
}

/// Drops a leading sort key: `01_programs`, `1-macros`, `2.qc`.
///
/// Numbering folders to force an order is near-universal in clinical projects
/// and is not part of the name.
fn strip_ordering(name: &str) -> String {
    let trimmed = name.trim_start_matches(|c: char| c.is_ascii_digit());
    if trimmed.len() == name.len() {
        return name.to_string();
    }
    trimmed.trim_start_matches(['_', '-', '.', ' ']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| (*p).to_string()).collect()
    }

    #[test]
    fn a_conventional_study_is_read_correctly() {
        let layout = detect(
            &paths(&[
                "setup/01_libnames.sas",
                "macros/m_derive.sas",
                "pgm/sdtm/dm.sas",
                "pgm/adam/adsl.sas",
                "qc/v_adsl.sas",
            ]),
            &paths(&["output/t_14_1_1.rtf", "logs/adsl.log"]),
        );

        assert_eq!(layout.area("setup/01_libnames.sas"), Some(Area::Setup));
        assert_eq!(layout.area("macros/m_derive.sas"), Some(Area::Macros));
        assert_eq!(layout.area("pgm/sdtm/dm.sas"), Some(Area::Programs));
        assert_eq!(layout.area("pgm/adam/adsl.sas"), Some(Area::Programs));
        assert_eq!(layout.area("qc/v_adsl.sas"), Some(Area::Qc));
        assert_eq!(layout.area("output/t_14_1_1.rtf"), Some(Area::Output));
        assert_eq!(layout.area("logs/adsl.log"), Some(Area::Logs));
    }

    #[test]
    fn a_tlf_folder_is_code_or_output_depending_on_what_is_in_it() {
        // The case that forces detection to see both lists. Same folder name,
        // opposite meanings, and nothing but the contents to tell them apart.
        let writes = detect(&paths(&["tlf/t_14_1_1.sas"]), &[]);
        assert_eq!(writes.area("tlf/t_14_1_1.sas"), Some(Area::Programs));

        let lands = detect(&[], &paths(&["tlf/t_14_1_1.rtf"]));
        assert_eq!(lands.area("tlf/t_14_1_1.rtf"), Some(Area::Output));
    }

    #[test]
    fn ordering_prefixes_are_not_part_of_the_name() {
        let layout = detect(
            &paths(&["01_setup/libnames.sas", "3-macros/m.sas", "2.qc/v.sas"]),
            &[],
        );
        assert_eq!(layout.area("01_setup/libnames.sas"), Some(Area::Setup));
        assert_eq!(layout.area("3-macros/m.sas"), Some(Area::Macros));
        assert_eq!(layout.area("2.qc/v.sas"), Some(Area::Qc));
    }

    #[test]
    fn an_unrecognised_folder_is_left_alone() {
        // The honest failure. `sasfiles` might be anything, and filing it under
        // Programs on a hunch is how a study's setup folder ends up being told
        // its libname statements are hardcoded paths.
        let layout = detect(&paths(&["sasfiles/a.sas", "wibble/b.sas"]), &[]);
        assert_eq!(layout.area("sasfiles/a.sas"), None);
        assert_eq!(layout.area("wibble/b.sas"), None);
        assert!(layout.is_empty());
    }

    #[test]
    fn a_program_in_the_project_root_belongs_to_no_folder() {
        let layout = detect(&paths(&["driver.sas", "pgm/adsl.sas"]), &[]);
        assert_eq!(layout.area("driver.sas"), None);
        assert_eq!(layout.area("pgm/adsl.sas"), Some(Area::Programs));
    }

    #[test]
    fn a_nested_qc_folder_beats_the_programs_folder_around_it() {
        let layout = detect(
            &paths(&["programs/adsl.sas", "programs/qc/v_adsl.sas"]),
            &[],
        );
        assert_eq!(layout.area("programs/adsl.sas"), Some(Area::Programs));
        assert_eq!(layout.area("programs/qc/v_adsl.sas"), Some(Area::Qc));
    }

    #[test]
    fn a_meaningless_leaf_falls_back_to_the_folder_above_it() {
        let layout = detect(&paths(&["pgm/01/adsl.sas"]), &[]);
        assert_eq!(layout.area("pgm/01/adsl.sas"), Some(Area::Programs));
    }

    #[test]
    fn an_output_name_holding_code_is_not_believed() {
        // `reports/build_report.sas` is a program, whatever the folder is
        // called. Calling it Output would exclude it from every code rule.
        let layout = detect(&paths(&["reports/build_report.sas"]), &[]);
        assert_eq!(layout.area("reports/build_report.sas"), None);
    }

    #[test]
    fn a_code_name_holding_no_code_is_not_believed() {
        let layout = detect(&[], &paths(&["macros/README.md"]));
        assert!(layout.is_empty());
    }

    #[test]
    fn an_empty_project_detects_nothing() {
        assert!(detect(&[], &[]).is_empty());
    }

    #[test]
    fn configuration_replaces_detection_rather_than_adding_to_it() {
        let sas = paths(&["setup/01.sas", "macros/m.sas", "pgm/adsl.sas"]);
        let configured = Layout::new([(Area::Programs, "pgm".to_string())]);

        let resolved = resolve(&configured, &sas, &[]);
        assert_eq!(resolved.area("pgm/adsl.sas"), Some(Area::Programs));
        assert_eq!(
            resolved.area("setup/01.sas"),
            None,
            "a detected setup folder must not be added to a written layout"
        );
    }

    #[test]
    fn detection_runs_only_when_nothing_was_configured() {
        let sas = paths(&["setup/01.sas"]);
        let resolved = resolve(&Layout::default(), &sas, &[]);
        assert_eq!(resolved.area("setup/01.sas"), Some(Area::Setup));
    }
}
