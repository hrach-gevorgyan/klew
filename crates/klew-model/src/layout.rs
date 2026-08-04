//! Where a study keeps its things.
//!
//! Every organisation nests differently — `pgm/adam`, `programs/analysis`,
//! `sas/derive`, `1_programs` — and several rules are only correct once they
//! know which is which. A hardcoded path in a setup program is the *right*
//! answer; the same line in a derivation program is a finding. Without this
//! type Klew had no way to tell those apart and reported both.
//!
//! Areas are matched on a directory prefix of the program's project-relative
//! path, forward slashes, as recorded in the file registry.

use serde::{Deserialize, Serialize};

/// What a folder in the study is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Area {
    /// Librefs, filerefs, global options. The one place an absolute path
    /// belongs, because something has to name the machine eventually.
    Setup,
    /// Shared macro definitions.
    Macros,
    /// Production analysis programs.
    Programs,
    /// Independent QC or validation programs.
    Qc,
    /// Where deliverables land. Holds no code.
    Output,
    /// Where run logs land. Holds no code.
    Logs,
}

impl Area {
    /// The word to use in a report. Lower case; callers capitalise.
    pub fn label(self) -> &'static str {
        match self {
            Area::Setup => "setup",
            Area::Macros => "macros",
            Area::Programs => "programs",
            Area::Qc => "QC",
            Area::Output => "output",
            Area::Logs => "logs",
        }
    }

    /// Whether SAS programs are expected here. `Output` and `Logs` hold
    /// products of a run, not code, which is what lets detection tell a `tlf`
    /// program folder from a `tlf` output folder without being told.
    pub fn holds_code(self) -> bool {
        !matches!(self, Area::Output | Area::Logs)
    }
}

/// The study's folder structure, as configured or as detected.
///
/// Empty by default, and an empty layout means "not known" rather than "no
/// folders": every consumer treats `area()` returning `None` as an absence of
/// evidence, never as evidence of absence. A rule that fired *because* a path
/// was unclassified would punish every project that has not written a config.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    /// Directory prefixes per area, project-relative, forward slashes, no
    /// trailing slash. Several per area: `pgm/sdtm` and `pgm/adam` are both
    /// program folders.
    entries: Vec<(Area, String)>,
}

impl Layout {
    /// Builds a layout from `(area, prefix)` pairs. Prefixes are normalized:
    /// backslashes become forward slashes, and leading and trailing slashes
    /// and `./` are stripped, so a config may write any of them.
    pub fn new(entries: impl IntoIterator<Item = (Area, String)>) -> Layout {
        let mut entries: Vec<(Area, String)> = entries
            .into_iter()
            .filter_map(|(area, prefix)| normalize(&prefix).map(|p| (area, p)))
            .collect();
        entries.sort();
        entries.dedup();
        Layout { entries }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[(Area, String)] {
        &self.entries
    }

    /// The area a project-relative path sits in, or `None` if no folder claims
    /// it.
    ///
    /// The **longest** matching prefix wins. A study with `programs` as its
    /// production folder and `programs/qc` as its QC folder is ordinary, and
    /// resolving that by declaration order would make the config's line order
    /// silently significant.
    pub fn area(&self, path: &str) -> Option<Area> {
        let path = normalize(path)?;
        self.entries
            .iter()
            .filter(|(_, prefix)| covers(prefix, &path))
            .max_by_key(|(_, prefix)| prefix.len())
            .map(|(area, _)| *area)
    }

    /// Whether a path sits in a folder of this area.
    pub fn is_in(&self, path: &str, area: Area) -> bool {
        self.area(path) == Some(area)
    }

    /// Every prefix declared for one area.
    pub fn prefixes(&self, area: Area) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|(a, _)| *a == area)
            .map(|(_, prefix)| prefix.as_str())
            .collect()
    }
}

/// True when `path` is inside the directory `prefix`.
///
/// The boundary check is what stops `pgm` from claiming `pgm_archive/x.sas`.
/// Matching on a bare `starts_with` looks right and is wrong for exactly the
/// sibling folders people create when they archive something.
fn covers(prefix: &str, path: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    let Some(rest) = path.strip_prefix(prefix) else {
        return false;
    };
    rest.is_empty() || rest.starts_with('/')
}

/// Trims a path to the form the entries hold: forward slashes, no leading or
/// trailing separator, no `./`. Returns `None` for a path that normalizes to
/// nothing — a bare `.` or `/` names the project root, which is not a folder
/// and would otherwise claim every file in the study.
fn normalize(path: &str) -> Option<String> {
    let cleaned = path.replace('\\', "/");
    let cleaned = cleaned.trim_matches('/');
    let cleaned = cleaned.strip_prefix("./").unwrap_or(cleaned);
    let cleaned = cleaned.trim_matches('/');
    if cleaned.is_empty() || cleaned == "." {
        return None;
    }
    Some(cleaned.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new([
            (Area::Setup, "setup".to_string()),
            (Area::Macros, "macros".to_string()),
            (Area::Programs, "pgm/sdtm".to_string()),
            (Area::Programs, "pgm/adam".to_string()),
            (Area::Qc, "qc".to_string()),
            (Area::Output, "output".to_string()),
        ])
    }

    #[test]
    fn a_file_belongs_to_the_folder_it_sits_in() {
        let layout = layout();
        assert_eq!(layout.area("setup/01_libnames.sas"), Some(Area::Setup));
        assert_eq!(layout.area("macros/m_derive.sas"), Some(Area::Macros));
        assert_eq!(layout.area("pgm/adam/adsl.sas"), Some(Area::Programs));
        assert_eq!(layout.area("qc/v_adsl.sas"), Some(Area::Qc));
        assert_eq!(layout.area("output/t_14_1_1.rtf"), Some(Area::Output));
    }

    #[test]
    fn a_path_no_folder_claims_is_unknown_not_a_guess() {
        let layout = layout();
        assert_eq!(layout.area("adhoc/review.sas"), None);
        assert_eq!(layout.area("driver.sas"), None);
    }

    #[test]
    fn an_empty_layout_claims_nothing() {
        assert_eq!(Layout::default().area("setup/01_libnames.sas"), None);
        assert!(Layout::default().is_empty());
    }

    #[test]
    fn a_sibling_folder_sharing_a_prefix_is_not_claimed() {
        // The archive case. `pgm` must not swallow `pgm_archive`, or every
        // retired program is reported as production code.
        let layout = Layout::new([(Area::Programs, "pgm".to_string())]);
        assert_eq!(layout.area("pgm/adsl.sas"), Some(Area::Programs));
        assert_eq!(layout.area("pgm_archive/adsl.sas"), None);
        assert_eq!(layout.area("pgmtools/adsl.sas"), None);
    }

    #[test]
    fn the_deepest_folder_wins_not_the_first_declared() {
        // qc nested inside programs is an ordinary structure, and the answer
        // must not depend on which line the config wrote first.
        let nested = Layout::new([
            (Area::Programs, "programs".to_string()),
            (Area::Qc, "programs/qc".to_string()),
        ]);
        assert_eq!(nested.area("programs/adsl.sas"), Some(Area::Programs));
        assert_eq!(nested.area("programs/qc/v_adsl.sas"), Some(Area::Qc));

        let reversed = Layout::new([
            (Area::Qc, "programs/qc".to_string()),
            (Area::Programs, "programs".to_string()),
        ]);
        assert_eq!(reversed.area("programs/qc/v_adsl.sas"), Some(Area::Qc));
    }

    #[test]
    fn a_prefix_is_read_however_it_was_written() {
        let layout = Layout::new([
            (Area::Setup, "./setup/".to_string()),
            (Area::Macros, "\\macros\\shared".to_string()),
        ]);
        assert_eq!(layout.area("setup/01.sas"), Some(Area::Setup));
        assert_eq!(layout.area("macros/shared/m.sas"), Some(Area::Macros));
        assert_eq!(layout.prefixes(Area::Setup), vec!["setup"]);
    }

    #[test]
    fn the_project_root_is_not_a_folder() {
        // `root = "."` is the natural thing to write and would otherwise file
        // every program in the study under one area.
        let layout = Layout::new([
            (Area::Programs, ".".to_string()),
            (Area::Setup, "/".to_string()),
            (Area::Macros, "".to_string()),
        ]);
        assert!(layout.is_empty());
    }

    #[test]
    fn the_folder_itself_belongs_to_its_own_area() {
        let layout = layout();
        assert_eq!(layout.area("setup"), Some(Area::Setup));
    }

    #[test]
    fn only_code_folders_hold_code() {
        assert!(Area::Programs.holds_code());
        assert!(Area::Setup.holds_code());
        assert!(Area::Macros.holds_code());
        assert!(Area::Qc.holds_code());
        assert!(!Area::Output.holds_code());
        assert!(!Area::Logs.holds_code());
    }

    #[test]
    fn is_in_answers_for_one_area() {
        let layout = layout();
        assert!(layout.is_in("setup/01.sas", Area::Setup));
        assert!(!layout.is_in("pgm/adam/adsl.sas", Area::Setup));
    }
}
