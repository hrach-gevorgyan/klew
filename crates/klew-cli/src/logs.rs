//! Reading SAS logs.
//!
//! Optional input. Klew is a static analyser and works without ever seeing a
//! log; where logs are available they answer questions the source cannot —
//! whether the run actually succeeded, and whether the outputs on disk came
//! from the code as it stands now.
//!
//! Nothing here infers a log. A study that was not given one reports "no logs
//! were provided", never "no errors found", because those are different
//! statements and only one of them is true.

use std::path::Path;

use klew_model::{LogEntry, LogLevel, LogSummary};

/// What a log line has to contain to be worth reporting.
///
/// The list is the one a working clinical programmer keeps: the patterns their
/// own log-checking macro scans for, in the order of how much trouble each one
/// means. `ERROR` and `WARNING` are the easy half and every tool finds them.
/// The rest are how a SAS program produces a wrong answer while the run
/// finishes green, and they are the reason a log is worth reading at all.
///
/// The band decides which finding a line lands in, not what SAS called it. An
/// uninitialized variable is a `NOTE:` and it means a number is wrong, so it
/// outranks a `WARNING:` about a style sheet. Sorting by SAS's own word would
/// put the dangerous ones underneath the harmless ones.
///
/// A pattern's phrase is its identity for counting — same phrase, same row in
/// the per-pattern table. Do not reuse a phrase between two patterns.
const PATTERNS: &[(LogLevel, &str, &str)] = &[
    // ---- the run is wrong ------------------------------------------------
    (LogLevel::Error, "ERROR", "error"),
    (LogLevel::Error, "ATTN:", "an attention line"),
    (
        LogLevel::Error,
        "uninitialized",
        "a variable was read before it was set",
    ),
    (
        LogLevel::Error,
        "repeats of BY values",
        "a many-to-many merge",
    ),
    (
        LogLevel::Error,
        "variables have conflicting",
        "the same variable defined two ways",
    ),
    (
        LogLevel::Error,
        "Division by zero detected",
        "division by zero",
    ),
    (LogLevel::Error, "NOTE: Invalid", "invalid data or argument"),
    // ---- the run finished and something is off ---------------------------
    (LogLevel::Warning, "WARNING", "warning"),
    (
        LogLevel::Warning,
        "Character values have been converted to numeric",
        "text read as a number",
    ),
    (
        LogLevel::Warning,
        "Numeric values have been converted to character",
        "a number read as text",
    ),
    (
        LogLevel::Warning,
        "Missing values were generated",
        "missing values were generated",
    ),
    (
        LogLevel::Warning,
        "will be overwritten by",
        "a value overwritten by a later one",
    ),
    (
        LogLevel::Warning,
        "Character variables have defaulted to a length of 200",
        "a character variable defaulted to length 200",
    ),
    (
        LogLevel::Warning,
        "was not found or could not be loaded",
        "a format or catalogue entry was missing",
    ),
    (
        LogLevel::Warning,
        "Mathematical operations could not",
        "arithmetic that could not be done",
    ),
    (
        LogLevel::Warning,
        "operations could not be performed",
        "operations that could not be performed",
    ),
    (
        LogLevel::Warning,
        "W.D format",
        "a value did not fit its format",
    ),
    (
        LogLevel::Warning,
        "duplicate key values were deleted",
        "duplicate keys dropped by a sort",
    ),
    (
        LogLevel::Warning,
        "has 0 observations",
        "a step produced no rows",
    ),
    // ---- worth a look ----------------------------------------------------
    (LogLevel::Note, "unequal", "an unequal comparison"),
    (
        LogLevel::Note,
        "outside the axis range",
        "a point plotted off the axis",
    ),
];

/// Lines that match a pattern and mean nothing.
///
/// `WARNING: Could not locate style reference` is written by ODS on every run
/// in some setups. One line that always appears is one line a reader learns to
/// scroll past, and the habit does not stop at that line.
const IGNORED: &[&str] = &["Could not locate style reference"];

/// Every pattern, as `(the text in the log, the phrase in the report)`.
///
/// Exposed so `klew.toml` can be checked against it. A `[logs] ignore` entry
/// that matches nothing is a typo, and a typo there means a team believes they
/// have switched a pattern off while it keeps appearing.
pub fn known_patterns() -> Vec<(&'static str, &'static str)> {
    PATTERNS
        .iter()
        .map(|(_, pattern, what)| (*pattern, *what))
        .collect()
}

/// Whether a `[logs] ignore` entry names a pattern.
///
/// Either form is accepted: the text as it appears in the log, or the phrase as
/// it appears in the report. Both are in front of the person writing the
/// config — one in the log they are tired of reading, the other on the card
/// they want rid of — and making them look up a third name for it would be a
/// small cruelty with no benefit.
pub fn names_a_pattern(entry: &str) -> bool {
    let entry = entry.trim();
    PATTERNS.iter().any(|(_, pattern, what)| {
        pattern.eq_ignore_ascii_case(entry) || what.eq_ignore_ascii_case(entry)
    })
}

/// Reads every `.log` under `root`, pairing each with the program it belongs
/// to by file stem.
///
/// `ignore` holds patterns this study has switched off, in either accepted
/// form. Suppressed lines are dropped at the scan, so they never reach a count.
///
/// A log with no matching program is still reported — it is evidence about the
/// study, and silently dropping it would be the same mistake as silently
/// dropping a parse failure.
pub fn read_logs(root: &Path, programs: &[String], ignore: &[String]) -> Vec<LogSummary> {
    let mut out = Vec::new();
    let mut paths = Vec::new();
    collect(root, &mut paths);
    paths.sort();

    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            // Unreadable rather than absent: reported so a lead does not
            // mistake "could not open" for "clean".
            out.push(LogSummary {
                path: display_path(root, &path),
                program: None,
                errors: 0,
                warnings: 0,
                notes: 0,
                entries: Vec::new(),
                unreadable: true,
                modified: None,
            });
            continue;
        };

        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let program = programs
            .iter()
            .find(|p| {
                Path::new(p)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_ascii_lowercase())
                    == Some(stem.clone())
            })
            .cloned();

        let entries = scan(&text, ignore);
        out.push(LogSummary {
            path: display_path(root, &path),
            program,
            errors: entries
                .iter()
                .filter(|e| e.level == LogLevel::Error)
                .count() as u32,
            warnings: entries
                .iter()
                .filter(|e| e.level == LogLevel::Warning)
                .count() as u32,
            notes: entries.iter().filter(|e| e.level == LogLevel::Note).count() as u32,
            entries,
            unreadable: false,
            modified: std::fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64),
        });
    }

    out
}

/// Every reportable line in one log, minus anything this study switched off.
fn scan(text: &str, ignore: &[String]) -> Vec<LogEntry> {
    let mut out = Vec::new();

    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if IGNORED.iter().any(|ignored| line.contains(ignored)) {
            continue;
        }
        for (level, pattern, what) in PATTERNS {
            // `ERROR` and `WARNING` only count at the start of a line. SAS
            // writes them there, and a title reading "Standard error of the
            // mean" is not a failure.
            let matched = if *pattern == "ERROR" || *pattern == "WARNING" {
                trimmed.starts_with(pattern)
            } else {
                line.contains(pattern)
            };
            if !matched {
                continue;
            }
            // Suppressed at the scan rather than at the finding, so a switched-off
            // pattern never reaches a count. A number that silently includes
            // lines the reader was told are hidden is worse than no number.
            if ignore.iter().any(|entry| {
                let entry = entry.trim();
                pattern.eq_ignore_ascii_case(entry) || what.eq_ignore_ascii_case(entry)
            }) {
                break;
            }
            out.push(LogEntry {
                level: *level,
                line: index as u32 + 1,
                what: (*what).to_string(),
                text: line.trim().chars().take(200).collect(),
            });
            break;
        }
    }

    out
}

fn collect(dir: &Path, into: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, into);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("log"))
        {
            into.push(path);
        }
    }
}

fn display_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scanning with nothing switched off, which is the default and what
    /// most of these tests are about.
    fn scan_for_test(text: &str) -> Vec<LogEntry> {
        scan(text, &[])
    }

    #[test]
    fn every_pattern_has_its_own_phrase() {
        // The phrase is how the per-pattern count table is keyed. Two patterns
        // sharing one would silently merge into a single row.
        let mut seen = std::collections::BTreeSet::new();
        for (_, pattern, what) in PATTERNS {
            assert!(seen.insert(*what), "two patterns share the phrase {what:?}");
            assert!(!pattern.is_empty());
        }
    }

    #[test]
    fn a_style_reference_warning_is_not_reported() {
        // ODS writes this on every run in some setups. A line that always
        // appears is a line a reader learns to scroll past.
        let entries = scan_for_test(
            "WARNING: Could not locate style reference RTF.
",
        );
        assert!(entries.is_empty(), "{entries:?}");
    }

    #[test]
    fn the_dangerous_notes_outrank_an_ordinary_warning() {
        // The whole reason to read a log. Each of these is a `NOTE:` — SAS's
        // mildest word — and each means a number came out wrong while the run
        // finished green. Banding by SAS's own word would file them beneath a
        // WARNING about a style sheet.
        let log = "NOTE: Variable AGEGR1 is uninitialized.\n\
                   NOTE: MERGE statement has more than one data set with repeats of BY values.\n\
                   NOTE: Division by zero detected at line 88.\n\
                   NOTE: Invalid argument to function INPUT at line 12.\n\
                   ATTN: check the derivation below.\n\
                   WARNING: Variable AGE already exists on file WORK.X.\n";
        let entries = scan_for_test(log);

        assert_eq!(entries.len(), 6, "{entries:?}");
        assert_eq!(
            entries
                .iter()
                .filter(|e| e.level == LogLevel::Error)
                .count(),
            5,
            "the five that mean the data is wrong: {entries:?}"
        );
        assert_eq!(entries[5].level, LogLevel::Warning);
    }

    #[test]
    fn a_type_conversion_is_reported_but_does_not_outrank_an_error() {
        // Common, usually deliberate, occasionally the reason a numeric field
        // sorts as text. Worth reporting, not worth ranking with the ones that
        // mean a number is wrong.
        let entries = scan_for_test(
            "NOTE: Numeric values have been converted to character values at line 42.\n\
             NOTE: Character values have been converted to numeric values at line 51.\n",
        );
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e.level == LogLevel::Warning));
        assert_eq!(entries[0].what, "a number read as text");
        assert_eq!(entries[1].what, "text read as a number");
    }

    #[test]
    fn the_quieter_half_is_reported_as_notes() {
        let entries = scan_for_test(
            "NOTE: The data set WORK.EMPTY has 0 observations and 4 variables.\n\
             WARNING: Data point 412 outside the axis range.\n\
             NOTE: Values are unequal in 3 records.\n",
        );
        let levels: Vec<LogLevel> = entries.iter().map(|e| e.level).collect();
        assert_eq!(
            levels,
            vec![LogLevel::Warning, LogLevel::Warning, LogLevel::Note],
            "{entries:?}"
        );
    }

    #[test]
    fn the_word_error_inside_a_title_is_not_an_error() {
        // The near miss. `ERROR` counts where SAS writes it — at the start of
        // a line — and a report title is not a failed step.
        let entries = scan_for_test("title \"Standard error of the mean\";\n");
        assert!(entries.is_empty(), "{entries:?}");
    }

    #[test]
    fn a_real_error_is_found_even_when_indented() {
        let entries = scan_for_test("   ERROR: File RAW.DEMOG does not exist.\n");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert_eq!(entries[0].line, 1);
    }

    #[test]
    fn a_clean_log_reports_nothing() {
        let entries = scan_for_test(
            "NOTE: The data set SDTM.DM has 24 observations and 11 variables.\n\
             NOTE: DATA statement used (Total process time):\n",
        );
        assert!(entries.is_empty(), "{entries:?}");
    }

    #[test]
    fn a_switched_off_pattern_never_reaches_a_count() {
        // The length-200 note appears on every run in some shops. Suppression
        // happens at the scan, not at the finding, so the number a reader sees
        // does not quietly include lines they were told are hidden.
        let log = "NOTE: Character variables have defaulted to a length of 200.
                   NOTE: Variable BASE is uninitialized.
";

        assert_eq!(scan(log, &[]).len(), 2);

        let quiet = scan(
            log,
            &["Character variables have defaulted to a length of 200".to_string()],
        );
        assert_eq!(quiet.len(), 1);
        assert_eq!(quiet[0].what, "a variable was read before it was set");
    }

    #[test]
    fn a_pattern_can_be_named_the_way_the_report_says_it() {
        // Both forms are in front of whoever writes the config: the log text
        // they are tired of reading, and the phrase on the card they want rid
        // of. Making them look up a third name would be a small cruelty.
        let log = "NOTE: The data set WORK.X has 0 observations and 4 variables.
";
        assert_eq!(scan(log, &["a step produced no rows".to_string()]).len(), 0);
        assert_eq!(scan(log, &["has 0 observations".to_string()]).len(), 0);
        assert_eq!(scan(log, &["A STEP PRODUCED NO ROWS".to_string()]).len(), 0);
    }

    #[test]
    fn switching_one_pattern_off_leaves_the_others_alone() {
        let log = "ERROR: File RAW.DEMOG does not exist.
                   NOTE: Variable BASE is uninitialized.
";
        let quiet = scan(log, &["a variable was read before it was set".to_string()]);
        assert_eq!(quiet.len(), 1);
        assert_eq!(quiet[0].level, LogLevel::Error);
    }

    #[test]
    fn an_ignore_entry_is_recognised_only_if_it_names_something() {
        assert!(names_a_pattern("has 0 observations"));
        assert!(names_a_pattern("  a step produced no rows  "));
        assert!(!names_a_pattern("has 0 observation"));
        assert!(!names_a_pattern(""));
    }

    #[test]
    fn every_pattern_can_be_named_by_both_of_its_forms() {
        for (pattern, what) in known_patterns() {
            assert!(names_a_pattern(pattern), "log text {pattern:?}");
            assert!(names_a_pattern(what), "report phrase {what:?}");
        }
    }
}
