//! One audit, start to finish: read the folder, run the phases, write the
//! report, its JSON, and the workbook a reviewer edits.
//!
//! Here rather than in `main` because there are two front ends — the command
//! line and the desktop window — and an audit that behaves differently
//! depending on which one started it would be indefensible in a regulated
//! setting. Both call this. Everything either of them adds is presentation:
//! argument parsing on one side, a folder picker on the other.
//!
//! Progress is reported through `say` rather than printed, for the same
//! reason: the terminal writes it to stderr, the window puts it in a panel,
//! and the words are identical because they are written once.

use std::path::{Path, PathBuf};

use klew_model::AuditResult;

use crate::{audit::AuditOptions, config::Config, review::ReviewRecord};

/// The decisions to carry forward from `path` — the newest report, or
/// whatever `--review-from` named.
///
/// A workbook next to it, same stem, wins: that is where a reviewer actually
/// works once `audit.xlsx` exists (D053), and `audit.html` stops being
/// resaved. Its absence — an older study, or a report copied without its
/// workbook — falls back to reading the report itself, exactly as before
/// this existed.
fn load_reviews(path: &Path) -> Result<ReviewRecord, String> {
    let workbook = path.with_extension("xlsx");
    if workbook.is_file() {
        ReviewRecord::from_workbook(&workbook)
            .map_err(|error| format!("{}: {error}", workbook.display()))
    } else {
        ReviewRecord::from_report(path).map_err(|error| format!("{}: {error}", path.display()))
    }
}

pub struct Options<'a> {
    /// Where the report, its JSON, and the workbook go.
    pub output_dir: PathBuf,
    /// What the three files are called, without an extension.
    ///
    /// `audit` from the command line, where overwriting the last run is what
    /// somebody typing a command expects. The window stamps it —
    /// `audit_2026-08-06_1432` — so that yesterday's report, and the review
    /// written into it, is still there tomorrow.
    pub name: String,
    /// A directory of `.log` files from a real run. Without it the report says
    /// no logs were given, never that no errors were found.
    pub logs: Option<PathBuf>,
    /// A report somebody has reviewed, to carry its decisions forward. Without
    /// it the newest `audit*.html` already in the output folder is used. A
    /// workbook next to whichever report is chosen, same stem, wins over the
    /// report itself — see `load_reviews`.
    pub review_from: Option<PathBuf>,
    /// Unix seconds. Passed in so a run is reproducible and testable.
    pub now: i64,
    pub include_snippets: bool,
    /// Where progress goes. Called with one line at a time, already worded for
    /// a reader.
    pub say: &'a dyn Fn(&str),
}

pub struct Outcome {
    pub audit: AuditResult,
    pub json_path: PathBuf,
    pub html_path: PathBuf,
    pub xlsx_path: PathBuf,
    /// Findings that are neither closed nor a limitation — the number the
    /// front end puts in front of the user.
    pub to_fix: usize,
    pub in_review: usize,
    pub closed: usize,
    /// Things Klew could not follow. Not defects, and never added to `to_fix`.
    pub limitations: usize,
}

/// Runs everything and writes the report. `root` must be a directory.
pub fn run(root: &Path, options: &Options) -> Result<Outcome, String> {
    let say = options.say;

    let mut config = Config::load_from_project(root).map_err(|error| error.to_string())?;

    // Wall clock from here: the caller measures, never the analysis. Started
    // before the first file is opened, so the number is the work rather than
    // the process.
    let started = std::time::Instant::now();

    let (files, other, notes) = crate::discover::discover_all(root);
    for note in &notes {
        say(&format!("skipped: {note}"));
    }
    if files.is_empty() {
        return Err(format!("no .sas files under {}", root.display()));
    }

    // Several rules are only correct once they know which folder is which, so
    // the structure is settled before anything reads it.
    let sas_paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    let configured = !config.layout.is_empty();
    config.layout = crate::layout::resolve(&config.layout, &sas_paths, &other);
    // Detection is reported rather than applied quietly: a guess nobody sees
    // is a guess nobody can correct.
    say(&describe_layout(&config.layout, configured));

    // What the two modes mean in practice, said before the run rather than
    // left for the reader to infer from the findings.
    let files = match config.scan {
        crate::config::ScanMode::Everything => {
            if !other.is_empty() {
                say(&format!(
                    "reading everything under the study: {} SAS file(s) and {} other file(s) \
                     seen. Anything here that no program builds is reported as unexplained.",
                    files.len(),
                    other.len()
                ));
            }
            files
        }
        crate::config::ScanMode::Declared => {
            let (inside, outside): (Vec<_>, Vec<_>) = files
                .into_iter()
                .partition(|file| config.layout.area(&file.path).is_some());
            if !outside.is_empty() {
                let mut names: Vec<&str> = outside.iter().map(|f| f.path.as_str()).collect();
                names.sort_unstable();
                say(&format!(
                    "reading declared folders only: {} SAS file(s) outside them were not read, \
                     starting with {}",
                    names.len(),
                    names.iter().take(3).copied().collect::<Vec<_>>().join(", ")
                ));
            }
            inside
        }
    };

    // A reviewed report first, because that is what the reviewer handed back.
    // Otherwise the report about to be overwritten, so re-running never loses
    // a decision.
    let previous = options
        .review_from
        .clone()
        .or_else(|| newest_report(&options.output_dir));
    let reviews = match &previous {
        Some(path) => {
            let record = load_reviews(path)?;
            if !record.is_empty() {
                say(&format!(
                    "{}: {} in review, {} closed, carried forward",
                    path.display(),
                    record.in_review(),
                    record.closed()
                ));
            }
            record
        }
        None => {
            let record = ReviewRecord::load(root).map_err(|error| error.to_string())?;
            if !record.is_empty() {
                say(&format!(
                    "{}: {} in review, {} closed",
                    crate::review::FILE_NAME,
                    record.in_review(),
                    record.closed()
                ));
            }
            record
        }
    };

    let mut audit = crate::audit::run(
        root,
        &files,
        &config,
        &AuditOptions {
            include_snippets: options.include_snippets,
            now: options.now,
            reviews,
            logs: options.logs.clone(),
            other_paths: other,
        },
    );

    // Stamped, not measured inside: `audit::run` returns identical bytes for
    // identical code, and it stays that way.
    audit.duration_ms = started.elapsed().as_millis() as u64;
    audit.platform = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);

    let json = klew_report::render_json(&audit).map_err(|e| format!("cannot write JSON: {e}"))?;
    let html = klew_report::render_html(&audit).map_err(|e| format!("cannot write HTML: {e}"))?;
    let xlsx =
        klew_report::render_xlsx(&audit).map_err(|e| format!("cannot write worksheet: {e}"))?;

    std::fs::create_dir_all(&options.output_dir)
        .map_err(|e| format!("cannot create {}: {e}", options.output_dir.display()))?;

    // The second of the only two fatal errors (ARCHITECTURE.md).
    let json_path = options.output_dir.join(format!("{}.json", options.name));
    let html_path = options.output_dir.join(format!("{}.html", options.name));
    let xlsx_path = options.output_dir.join(format!("{}.xlsx", options.name));
    std::fs::write(&json_path, &json)
        .map_err(|e| format!("cannot write {}: {e}", json_path.display()))?;
    std::fs::write(&html_path, &html)
        .map_err(|e| format!("cannot write {}: {e}", html_path.display()))?;
    std::fs::write(&xlsx_path, &xlsx)
        .map_err(|e| format!("cannot write {}: {e}", xlsx_path.display()))?;

    let count = |wanted: klew_model::ReviewStatus| {
        audit
            .findings
            .iter()
            .filter(|f| f.status() == wanted)
            .count()
    };
    let limitations = audit
        .findings
        .iter()
        .filter(|f| f.kind == klew_model::FindingKind::Limitation)
        .count();
    // Closed findings are out of the count and still in the report. In review
    // stays in: somebody looking at a finding has not dealt with it.
    let to_fix = audit
        .findings
        .iter()
        .filter(|f| f.kind == klew_model::FindingKind::Problem && !f.is_closed())
        .count();

    Ok(Outcome {
        to_fix,
        in_review: count(klew_model::ReviewStatus::InReview),
        closed: count(klew_model::ReviewStatus::Closed),
        limitations,
        audit,
        json_path,
        html_path,
        xlsx_path,
    })
}

/// The folder structure the run will use, in one line.
///
/// Said out loud on every run because it decides what several rules mean: a
/// program in `qc/` is a check on something, the same file in `programs/` is
/// the thing being checked.
pub fn describe_layout(layout: &klew_model::Layout, configured: bool) -> String {
    if layout.is_empty() {
        return "layout: no recognised folders. Rules that depend on knowing setup \
                from production code will treat every program the same. Set [layout] \
                in klew.toml to fix that."
            .to_string();
    }

    let source = if configured {
        "from klew.toml"
    } else {
        "detected"
    };
    let parts: Vec<String> = layout
        .entries()
        .iter()
        .map(|(area, prefix)| format!("{}={prefix}", area.label()))
        .collect();
    format!("layout ({source}): {}", parts.join("  "))
}

/// The most recent report in a folder, whatever it is called.
///
/// Reports are stamped with the moment they were written, so "the one to carry
/// decisions forward from" is the newest rather than a fixed name. Chosen by
/// filename rather than by modification time: a file copied off a network
/// drive arrives with a fresh timestamp and would otherwise win over the
/// report somebody actually reviewed last.
fn newest_report(folder: &Path) -> Option<PathBuf> {
    let mut reports: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
                && path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .is_some_and(|stem| stem == "audit" || stem.starts_with("audit_"))
        })
        .collect();
    reports.sort();
    reports.pop()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join("klew_pipeline_test").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        for file in files {
            std::fs::write(dir.join(file), "<html></html>").expect("write");
        }
        dir
    }

    #[test]
    fn the_newest_stamped_report_is_the_one_to_carry_decisions_from() {
        // Stamps sort the way they read, so the latest run wins by name.
        let dir = folder(
            "stamped",
            &[
                "audit_2026-08-05_0900.html",
                "audit_2026-08-06_1432.html",
                "audit_2026-08-06_0801.html",
            ],
        );
        assert_eq!(
            newest_report(&dir)
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())),
            Some("audit_2026-08-06_1432.html".to_string())
        );
    }

    #[test]
    fn an_unstamped_report_is_used_only_when_it_is_the_only_one() {
        // The command line writes audit.html and overwrites it every run; a
        // stamped report is something somebody kept. So the stamped one wins,
        // and the plain one is picked only when nothing else is there.
        let alone = folder("alone", &["audit.html"]);
        assert!(newest_report(&alone).is_some());

        let both = folder("both", &["audit.html", "audit_2026-08-05_0900.html"]);
        assert_eq!(
            newest_report(&both)
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())),
            Some("audit_2026-08-05_0900.html".to_string())
        );
    }

    #[test]
    fn nothing_that_is_not_a_report_is_mistaken_for_one() {
        // A study's own outputs live in folders like this one.
        let dir = folder(
            "outputs",
            &["t_14_1_01_disp.html", "notes.html", "audit.json"],
        );
        assert_eq!(newest_report(&dir), None);
    }

    fn minimal_audit() -> klew_model::AuditResult {
        let mut audit: klew_model::AuditResult = serde_json::from_str(
            r#"{"schema_version":"0.6.0","klew_version":"0.1.0","generated_at":0,
                "project":{"root":"s","name":"s","file_count":0,"scanned_at":0,
                           "code_identity":"","hash_algorithm":""},
                "files":[],"entities":[],"edges":[],"findings":[],
                "metrics":{"total_loc":0,"program_count":0,"macro_count":0,
                           "resolution_coverage":1.0,"permanent_dataset_count":0,
                           "work_dataset_count":0,"step_census":{}},
                "diagnostics":[],
                "config":{"risk_weights":{},"thresholds":{},"disabled_rules":[],
                          "severity_overrides":{},"rule_ignores":{},"no_snippets":false}}"#,
        )
        .expect("a minimal audit");
        audit.findings.push(klew_model::Finding {
            id: klew_model::FindingId(1),
            rule: klew_model::RuleId::new("HARD001"),
            kind: klew_model::FindingKind::Problem,
            review: None,
            key: "HARD001|a.sas|A path".to_string(),
            severity: klew_model::Severity::Medium,
            category: klew_model::FindingCategory::Maintainability,
            title: "A path".to_string(),
            detail: "detail".to_string(),
            remedy: None,
            locations: vec![klew_model::SourceSpan {
                file: klew_model::FileId(0),
                line_start: 1,
                line_end: 1,
                col_start: 1,
                col_end: 1,
            }],
            instances: vec![],
            summary: None,
            entities: vec![],
            evidence: klew_model::Evidence::ExternalInclude {
                target: "x".to_string(),
            },
            snippet: None,
        });
        audit
    }

    #[test]
    fn a_workbook_next_to_the_report_wins_over_the_reports_own_review_block() {
        // The report was never resaved this time — only the workbook was
        // edited — so the html's embedded review is stale and the workbook is
        // the truth.
        let dir = folder("workbook_wins", &[]);
        let audit = minimal_audit();

        let html_path = dir.join("audit.html");
        std::fs::write(
            &html_path,
            klew_report::render_html(&audit).expect("renders"),
        )
        .unwrap();

        let mut closed = audit.clone();
        closed.findings[0].review = Some(klew_model::Review {
            status: klew_model::ReviewStatus::Closed,
            reason: "closed in the workbook".to_string(),
            who: "L".to_string(),
            date: "2026-08-06".to_string(),
        });
        std::fs::write(
            dir.join("audit.xlsx"),
            klew_report::render_xlsx(&closed).expect("renders"),
        )
        .unwrap();

        let record = load_reviews(&html_path).expect("reads");
        assert_eq!(
            record
                .review_of("HARD001|a.sas|A path")
                .expect("matched")
                .status,
            klew_model::ReviewStatus::Closed
        );
    }

    #[test]
    fn no_workbook_falls_back_to_the_reports_own_review_block() {
        let dir = folder("no_workbook", &[]);
        let mut audit = minimal_audit();
        audit.findings[0].review = Some(klew_model::Review {
            status: klew_model::ReviewStatus::InReview,
            reason: String::new(),
            who: "L".to_string(),
            date: "2026-08-06".to_string(),
        });
        let html_path = dir.join("audit.html");
        std::fs::write(
            &html_path,
            klew_report::render_html(&audit).expect("renders"),
        )
        .unwrap();

        let record = load_reviews(&html_path).expect("reads");
        assert_eq!(
            record
                .review_of("HARD001|a.sas|A path")
                .expect("matched")
                .status,
            klew_model::ReviewStatus::InReview
        );
    }
}
