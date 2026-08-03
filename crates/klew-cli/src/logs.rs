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
/// The four `NOTE:` patterns are the point of this list. `ERROR` and `WARNING`
/// are easy and every tool finds them; the notes below are how a SAS program
/// produces a wrong answer while finishing cleanly, and they are the reason a
/// log is worth reading at all.
const PATTERNS: &[(LogLevel, &str, &str)] = &[
    (LogLevel::Error, "ERROR", "error"),
    (
        LogLevel::Error,
        "uninitialized",
        "a variable was read before it was set",
    ),
    (
        LogLevel::Error,
        "have been converted to",
        "a value changed type on its own",
    ),
    (
        LogLevel::Error,
        "repeats of BY values",
        "a many-to-many merge",
    ),
    (LogLevel::Warning, "WARNING", "warning"),
    (
        LogLevel::Note,
        "Missing values were generated",
        "missing values were generated",
    ),
    (LogLevel::Note, "Division by zero", "division by zero"),
    (
        LogLevel::Note,
        "format was too small",
        "a value did not fit its format",
    ),
    (LogLevel::Note, "0 observations", "a step produced no rows"),
    (LogLevel::Note, "Invalid", "invalid data"),
];

/// Reads every `.log` under `root`, pairing each with the program it belongs
/// to by file stem.
///
/// A log with no matching program is still reported — it is evidence about the
/// study, and silently dropping it would be the same mistake as silently
/// dropping a parse failure.
pub fn read_logs(root: &Path, programs: &[String]) -> Vec<LogSummary> {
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

        let entries = scan(&text);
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

/// Every reportable line in one log.
fn scan(text: &str) -> Vec<LogEntry> {
    let mut out = Vec::new();

    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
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

    #[test]
    fn the_four_dangerous_notes_are_errors_not_notes() {
        // The whole reason to read a log. These finish cleanly and produce a
        // wrong answer, so they outrank the WARNINGs everything else reports.
        let log = "NOTE: Variable AGEGR1 is uninitialized.\n\
                   NOTE: Numeric values have been converted to character values.\n\
                   NOTE: MERGE statement has more than one data set with repeats of BY values.\n";
        let entries = scan(log);
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|e| e.level == LogLevel::Error));
    }

    #[test]
    fn the_word_error_inside_a_title_is_not_an_error() {
        // The near miss. `ERROR` counts where SAS writes it — at the start of
        // a line — and a report title is not a failed step.
        let entries = scan("title \"Standard error of the mean\";\n");
        assert!(entries.is_empty(), "{entries:?}");
    }

    #[test]
    fn a_real_error_is_found_even_when_indented() {
        let entries = scan("   ERROR: File RAW.DEMOG does not exist.\n");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert_eq!(entries[0].line, 1);
    }

    #[test]
    fn a_clean_log_reports_nothing() {
        let entries = scan(
            "NOTE: The data set SDTM.DM has 24 observations and 11 variables.\n\
             NOTE: DATA statement used (Total process time):\n",
        );
        assert!(entries.is_empty(), "{entries:?}");
    }
}
