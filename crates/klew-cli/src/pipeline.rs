//! One audit, start to finish: read the folder, run the phases, write the two
//! files.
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

pub struct Options<'a> {
    /// Where `audit.json` and `audit.html` go.
    pub output_dir: PathBuf,
    /// A directory of `.log` files from a real run. Without it the report says
    /// no logs were given, never that no errors were found.
    pub logs: Option<PathBuf>,
    /// A report somebody has reviewed, to carry its decisions forward. Without
    /// it the `audit.html` already in the output folder is used.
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
    let previous = options.review_from.clone().or_else(|| {
        let beside = options.output_dir.join("audit.html");
        beside.is_file().then_some(beside)
    });
    let reviews = match &previous {
        Some(path) => {
            let record = ReviewRecord::from_report(path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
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

    std::fs::create_dir_all(&options.output_dir)
        .map_err(|e| format!("cannot create {}: {e}", options.output_dir.display()))?;

    // The second of the only two fatal errors (ARCHITECTURE.md).
    let json_path = options.output_dir.join("audit.json");
    let html_path = options.output_dir.join("audit.html");
    std::fs::write(&json_path, &json)
        .map_err(|e| format!("cannot write {}: {e}", json_path.display()))?;
    std::fs::write(&html_path, &html)
        .map_err(|e| format!("cannot write {}: {e}", html_path.display()))?;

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
