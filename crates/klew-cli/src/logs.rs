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
/// own log-checking macro scans for. `ERROR` and `WARNING` are the easy half
/// and every tool finds them. The rest are how a SAS program produces a wrong
/// answer while the run finishes green, and they are the reason a log is worth
/// reading at all.
///
/// **Two bands, and the split is the domain expert's, not SAS's.** Seventeen
/// of these mean something is wrong and need fixing. Four are worth a look and
/// are rarely the whole story on their own:
///
/// * `will be overwritten by` — usually a deliberate rebuild.
/// * `defaulted to a length of 200` — untidy, and only a defect if the value
///   is then truncated somewhere else.
/// * `has 0 observations` — a legitimate empty table is common, and the shell
///   that reports it may well be correct.
/// * `duplicate key values were deleted` — what `nodupkey` is for.
///
/// Everything else is in the first band, including `unequal` (a comparison
/// that did not match is a QC failure) and `outside the axis range` (a subject
/// missing from a figure that otherwise looks finished).
///
/// The band decides which finding a line lands in, not what SAS called it. An
/// uninitialized variable is a `NOTE:` and it means a number is wrong; a
/// missing style sheet is a `WARNING:` and means nothing. Sorting by SAS's own
/// word would put the dangerous ones underneath the harmless ones.
///
/// A pattern's phrase is its identity for counting — same phrase, same row in
/// the per-pattern table. Do not reuse a phrase between two patterns.
const PATTERNS: &[(LogLevel, &str, &str)] = &[
    // ---- fix these -------------------------------------------------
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
    (
        LogLevel::Error,
        "Character values have been converted to numeric",
        "text read as a number",
    ),
    (
        LogLevel::Error,
        "Numeric values have been converted to character",
        "a number read as text",
    ),
    (
        LogLevel::Error,
        "Mathematical operations could not",
        "arithmetic that could not be done",
    ),
    (
        LogLevel::Error,
        "operations could not be performed",
        "operations that could not be performed",
    ),
    (
        LogLevel::Error,
        "W.D format",
        "a value did not fit its format",
    ),
    (LogLevel::Error, "unequal", "values that did not match"),
    (
        LogLevel::Error,
        "outside the axis range",
        "a point plotted off the axis",
    ),
    // ---- worth a check, and rarely the whole story -------------------
    //
    // These two were in the section above. Both are ordinary in a study that
    // is working: `if a > b` where a is missing generates a missing value,
    // and does so thousands of times in a real run; a format that could not
    // be loaded prints the variable unformatted and, under `options
    // nofmterr`, carries on. Neither is evidence that an output is wrong,
    // and putting them on a Critical card beside a step that stopped is how
    // a reader learns to skim the card that also holds the real ones.
    (
        LogLevel::Note,
        "Missing values were generated",
        "missing values were generated",
    ),
    // SAS writes this two ways depending on where it happens:
    //   ERROR: The format  was not found or could not be loaded.
    //   WARNING: Format  not found or couldn't be loaded for variable X.
    // The shared text is what both have; matching either wording alone left
    // the other unclassified, which is how the original pattern —
    // "was not found or could not be loaded" — matched nothing at all.
    (
        LogLevel::Note,
        "not found or c",
        "a format or catalogue entry was missing",
    ),
    (
        LogLevel::Note,
        "will be overwritten by",
        "a value overwritten by a later one",
    ),
    (
        LogLevel::Note,
        "Character variables have defaulted to a length of 200",
        "a character variable defaulted to length 200",
    ),
    (
        LogLevel::Note,
        "has 0 observations",
        "a step produced no rows",
    ),
    (
        LogLevel::Note,
        "duplicate key values were deleted",
        "duplicate keys dropped by a sort",
    ),
    // ---- last, because the loop stops at the first match ------------
    //
    // A catch-all above a specific pattern makes the specific one
    // unreachable: every WARNING line was classified as "warning" and the
    // rows below — a format that would not load, a value that did not fit
    // its format — were never reached. Anything still here is a warning
    // Klew has no more precise word for, and those are worth reading.
    (LogLevel::Error, "WARNING", "warning"),
];

/// Lines that match a pattern and mean nothing — or the opposite of it.
///
/// `WARNING: Could not locate style reference` is written by ODS on every run
/// in some setups. One line that always appears is one line a reader learns to
/// scroll past, and the habit does not stop at that line.
///
/// `No unequal values were found` is the more dangerous kind. It contains the
/// word `unequal` and it is what `PROC COMPARE` writes when everything
/// matched, so the `unequal` pattern reported four passing comparisons in
/// `abc001` as failures — a check that turns a pass into a finding is worse
/// than one that misses a failure, because it teaches a reader that the whole
/// family is noise.
///
/// This is the cost of matching on a substring. The alternative is a full
/// grammar for SAS log lines, which is a larger project than Klew, so the
/// answer is a short list of the phrases where the substring lies and a test
/// for each one.
const IGNORED: &[&str] = &[
    "Could not locate style reference",
    "No unequal values were found",
];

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
            // Always zero since the bands went from three to two. The field
            // stays because audit.json is a contract and a consumer reading
            // it should get 0 rather than a missing key.
            warnings: 0,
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
    fn the_lines_that_make_an_output_wrong_all_land_in_one_band() {
        // The split is the domain expert's, not SAS's. Every line below is a
        // NOTE: or a WARNING: — SAS's two mildest words — and each means
        // something is wrong. Banding by SAS's own word would file them
        // alongside the ones that are usually nothing.
        let log = "NOTE: Variable AGEGR1 is uninitialized.\n\
                   NOTE: MERGE statement has more than one data set with repeats of BY values.\n\
                   NOTE: Division by zero detected at line 88.\n\
                   NOTE: Invalid argument to function INPUT at line 12.\n\
                   NOTE: Numeric values have been converted to character values.\n\
                   NOTE: Values are unequal in 3 records.\n\
                   WARNING: Data point 412 outside the axis range.\n\
                   ATTN: check the derivation below.\n";
        let entries = scan_for_test(log);

        assert_eq!(entries.len(), 8, "{entries:?}");
        assert!(
            entries.iter().all(|e| e.level == LogLevel::Error),
            "these share one band: {entries:?}"
        );
    }

    #[test]
    fn two_lines_that_were_in_that_band_are_only_worth_a_check() {
        // Both used to be graded with the eight above, and neither belongs
        // there.
        //
        // `if a > b` where `a` is missing generates a missing value, and a
        // real run does it thousands of times — reporting it as evidence an
        // output is wrong is over-claiming on the study's most common note.
        //
        // A format that would not load prints the variable unformatted and,
        // under `options nofmterr`, carries on. Worth a look; not a wrong
        // number.
        //
        // Demoted, not dropped: both still appear, under the band that says
        // "worth a check" rather than the one that says the output is wrong.
        let entries = scan_for_test(
            "NOTE: Missing values were generated as a result of an operation.\n\
             NOTE: Format LBSTRESU was not found or could not be loaded.\n\
             WARNING: Format $SITEGRP not found or couldn't be loaded for variable SITEGRP.\n",
        );

        assert_eq!(entries.len(), 3, "{entries:?}");
        assert!(
            entries.iter().all(|e| e.level == LogLevel::Note),
            "{entries:?}"
        );
    }

    #[test]
    fn the_four_worth_a_check_are_kept_apart() {
        // Each of these is usually nothing: a deliberate rebuild, an untidy
        // length, a legitimately empty table, and what nodupkey is for.
        // Ranking them with the seventeen would train a reader to skim the
        // whole family.
        let log = "NOTE: Variable AGE will be overwritten by a later value.\n\
                   NOTE: Character variables have defaulted to a length of 200.\n\
                   NOTE: The data set WORK.EMPTY has 0 observations and 4 variables.\n\
                   NOTE: 12 duplicate key values were deleted.\n";
        let entries = scan_for_test(log);

        assert_eq!(entries.len(), 4);
        assert!(
            entries.iter().all(|e| e.level == LogLevel::Note),
            "the four stay in their own band: {entries:?}"
        );
    }

    #[test]
    fn a_comparison_that_passed_is_not_reported_as_a_failure() {
        // "No unequal values were found" is what PROC COMPARE writes when
        // everything matched, and it contains the word the pattern looks for.
        // Four passing comparisons in abc001 were reported as failures.
        //
        // A check that turns a pass into a finding is worse than one that
        // misses a failure: it teaches a reader that the whole family is
        // noise, and they stop reading the ones that are real.
        let clean = scan_for_test(
            "NOTE: No unequal values were found. All values compared are exactly equal.
",
        );
        assert!(clean.is_empty(), "{clean:?}");

        let real = scan_for_test(
            "NOTE: Values of 2 variables compared are unequal.
",
        );
        assert_eq!(real.len(), 1);
        assert_eq!(real[0].what, "values that did not match");
    }

    #[test]
    fn there_is_no_middle_band() {
        // Two tiers, so nothing may map to the third. A pattern quietly
        // landing in a band no rule reads would vanish from every report.
        assert!(
            PATTERNS
                .iter()
                .all(|(level, _, _)| *level != LogLevel::Warning),
            "the Warning band was removed and must stay empty"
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
