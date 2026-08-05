//! Critical means the output is wrong, not "there is a WARNING in the log".
//!
//! LOG001's insight is real and worth keeping: the lines that matter most are
//! the ones SAS calls *notes*, because those finish green.
//!
//!     NOTE: Variable BTOXGRL is uninitialized.
//!     WARNING: MERGE statement has more than one data set with repeats of BY values.
//!     NOTE: Invalid numeric data, LBSTRESC='<0.5' , at line 118 column 22.
//!     NOTE: Character values have been converted to numeric values.
//!     NOTE: Division by zero detected at line 44 column 31.
//!
//! Every one of those produces a wrong number in a run that exits cleanly.
//!
//! Two patterns were in that list and should not have been:
//!
//!     NOTE: Missing values were generated as a result of performing an
//!           operation on missing values.
//!     WARNING: Format  not found or couldn't be loaded for variable SITEGRP.
//!
//! The first happens in every study, thousands of times —  where
//!  is missing is ordinary SAS. The second, under ,
//! prints the variable unformatted and carries on.
//!
//! Both are worth a look, which is what LOG003 is for. Neither is evidence
//! that an output is wrong, and putting them on a Critical card beside a
//! stopped step is how a reader learns to skim the card.

use std::{fs, path::PathBuf};

use klew_model::LogLevel;

/// Scans one log written into the target directory.
fn scan(name: &str, text: &str) -> Vec<klew_model::LogEntry> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("log dir");
    fs::write(dir.join("10_adsl.log"), text).expect("write log");

    let summaries = klew_cli::logs::read_logs(&dir, &["programs/10_adsl.sas".to_string()], &[]);
    summaries.into_iter().flat_map(|s| s.entries).collect()
}

fn levels(name: &str, text: &str) -> Vec<LogLevel> {
    scan(name, text).into_iter().map(|e| e.level).collect()
}

#[test]
fn a_stopped_step_is_an_error() {
    let found = levels(
        "log_error",
        "ERROR: File REF.LAB_UNITS.DATA does not exist.
ERROR: The SAS System stopped processing this step.
",
    );
    assert!(!found.is_empty());
    assert!(found.iter().all(|l| *l == LogLevel::Error), "{found:?}");
}

#[test]
fn the_green_run_wrong_number_notes_are_errors() {
    // The whole point of the rule: none of these stops anything, and each one
    // produces a wrong number in a run that finishes clean.
    for (i, line) in [
        "NOTE: Variable BTOXGRL is uninitialized.",
        "WARNING: MERGE statement has more than one data set with repeats of BY values.",
        "NOTE: Invalid numeric data, LBSTRESC='<0.5' , at line 118 column 22.",
        "NOTE: Character values have been converted to numeric values at the places given by:",
        "NOTE: Division by zero detected at line 44 column 31.",
    ]
    .iter()
    .enumerate()
    {
        let found = levels(
            &format!("log_green{i}"),
            &format!(
                "{line}
"
            ),
        );
        assert!(
            found.contains(&LogLevel::Error),
            "should be an error: {line} -> {found:?}"
        );
    }
}

#[test]
fn missing_values_generated_is_only_worth_a_check() {
    let found = levels(
        "log_missing",
        "NOTE: Missing values were generated as a result of performing an operation on missing values.
",
    );
    assert_eq!(found, vec![LogLevel::Note], "ordinary SAS: {found:?}");
}

#[test]
fn a_format_that_could_not_be_loaded_is_only_worth_a_check() {
    let found = levels(
        "log_fmt",
        "WARNING: Format  not found or couldn't be loaded for variable SITEGRP.
",
    );
    assert_eq!(found, vec![LogLevel::Note], "{found:?}");
}
