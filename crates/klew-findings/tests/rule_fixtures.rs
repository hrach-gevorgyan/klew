//! The Phase 6 gate: every rule has a fixture that triggers it and a near-miss
//! that must not.
//!
//! The near-miss is the half that matters. Anyone can make a rule fire; the
//! hard part is not firing on legitimate code, and a rule without a near-miss
//! test is untested in the way that decides whether the tool gets used.
//!
//! Each fixture is either `RULES/{ID}_trigger.sas` or, where the rule needs
//! more than one program to mean anything, a directory `RULES/{ID}_trigger/`.

mod common;

use std::path::PathBuf;

use klew_model::{Area, ArtifactKind, Layout, RunArtifact};

use common::{context_for, fixtures_root, load_files};
use klew_findings::Thresholds;
use klew_model::Finding;

/// Every rule, with anything it needs configured for the fixture to be a fair
/// test of that rule alone.
struct Case {
    rule: &'static str,
    /// Thresholds set for this case, on top of the documented defaults.
    thresholds: &'static [(&'static str, f32)],
    /// Seconds since the file was modified, for the rules that care.
    age_seconds: i64,
}

const CASES: &[Case] = &[
    Case {
        rule: "TRACE001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "TRACE002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "TRACE003",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "TRACE004",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RISK001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RISK002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RISK003",
        thresholds: &[],
        age_seconds: 0,
    },
    // Two years old, which is past the twelve-month default.
    Case {
        rule: "RISK004",
        thresholds: &[],
        age_seconds: 63_072_000,
    },
    Case {
        rule: "RISK005",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RISK006",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DUP001",
        thresholds: &[("DUP001.min_tokens", 40.0)],
        age_seconds: 0,
    },
    Case {
        rule: "SAFE001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "SAFE002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "SAFE010",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "SAFE011",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "GPP021",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "SAFE020",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "SAFE021",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "GPP020",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "QC020",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "QC021",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DUP002",
        thresholds: &[("DUP002.min_tokens", 100.0)],
        age_seconds: 0,
    },
    Case {
        rule: "QC010",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "FMT001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "FMT002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DEAD001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DEAD002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DEAD004",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "HARD001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "HARD003",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "MAINT001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "MAINT002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "EFF001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN003",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN004",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN005",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN006",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "RUN007",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "TRACE005",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DOC001",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DOC002",
        thresholds: &[],
        age_seconds: 0,
    },
    Case {
        rule: "DOC003",
        thresholds: &[],
        age_seconds: 0,
    },
];

/// A fixture is a single file or a directory of them.
fn fixture_path(rule: &str, kind: &str) -> PathBuf {
    let rules = fixtures_root().join("rules");
    let file = rules.join(format!("{rule}_{kind}.sas"));
    if file.is_file() {
        return file;
    }
    rules.join(format!("{rule}_{kind}"))
}

fn run(case: &Case, kind: &str) -> Vec<Finding> {
    let path = fixture_path(case.rule, kind);
    assert!(
        path.exists(),
        "{} has no {kind} fixture at {}",
        case.rule,
        path.display()
    );

    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if path.is_file() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        files.push((name, std::fs::read(&path).expect("read fixture")));
    } else {
        collect_dir(&path, &path, &mut files);
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let project = load_files(files, Some(0), case.age_seconds);

    let mut thresholds = Thresholds::default();
    for (key, value) in case.thresholds {
        thresholds.0.insert((*key).to_string(), *value);
    }

    let mut context = context_for(&project, thresholds, Vec::new());
    if path.is_dir() {
        let programs: Vec<String> = project.paths.clone();
        let (artifacts, layout) = artifacts_in(&path, &programs);
        context.artifacts = artifacts;
        context.layout = layout;
    }

    klew_findings::evaluate(&context)
        .into_iter()
        .filter(|f| f.rule.as_str() == case.rule)
        .collect()
}

/// The non-SAS files in a directory fixture, as run artifacts.
///
/// The RUN rules read what a run left behind rather than what the code says,
/// so a fixture for one is a folder holding a program and the log next to it.
/// Sizes come from disk, which is what makes a zero-byte fixture testable at
/// all — an empty file cannot carry a comment saying it is meant to be empty.
///
/// Layout is assigned by folder name here rather than by the detector in
/// klew-cli, because klew-findings must not depend on it. The fixtures use
/// `logs/`, `output/` and `setup/`, which is the whole vocabulary needed.
fn artifacts_in(dir: &PathBuf, programs: &[String]) -> (Vec<RunArtifact>, Layout) {
    let mut files: Vec<(String, u64)> = Vec::new();
    collect_other(dir, dir, &mut files);
    files.sort();

    let mut entries: Vec<(Area, String)> = Vec::new();
    let mut artifacts = Vec::new();

    for (path, bytes) in files {
        let Some(folder) = path.split('/').next().filter(|f| *f != path) else {
            continue;
        };
        let area = match folder {
            "logs" => Area::Logs,
            "output" => Area::Output,
            _ => continue,
        };
        entries.push((area, folder.to_string()));

        let Some(extension) = path.rsplit_once('.').map(|(_, e)| e.to_string()) else {
            continue;
        };
        let Some(kind) = ArtifactKind::from_extension(&extension) else {
            continue;
        };

        let stem = stem_of(&path);
        artifacts.push(RunArtifact {
            program: programs
                .iter()
                .find(|p| stem_of(p).eq_ignore_ascii_case(&stem))
                .cloned(),
            path,
            kind,
            bytes,
            modified: None,
        });
    }

    // Programs and setup, so the RUN rules can tell one from the other.
    for program in programs {
        if let Some(folder) = program.split('/').next().filter(|f| *f != program) {
            let area = if folder == "setup" {
                Area::Setup
            } else {
                Area::Programs
            };
            entries.push((area, folder.to_string()));
        }
    }

    (artifacts, Layout::new(entries))
}

fn stem_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((base, _)) => base.to_ascii_lowercase(),
        None => name.to_ascii_lowercase(),
    }
}

fn collect_other(dir: &PathBuf, root: &PathBuf, out: &mut Vec<(String, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_other(&path, root, out);
        } else if !path.extension().is_some_and(|e| e == "sas") {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace(char::from(92), "/");
            let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            out.push((relative, bytes));
        }
    }
}

fn collect_dir(dir: &PathBuf, root: &PathBuf, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_dir(&path, root, out);
        } else if path.extension().is_some_and(|e| e == "sas") {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace(char::from(92), "/");
            if let Ok(bytes) = std::fs::read(&path) {
                out.push((relative, bytes));
            }
        }
    }
}

#[test]
fn every_rule_fires_on_its_trigger() {
    let mut silent = Vec::new();

    for case in CASES {
        let found = run(case, "trigger");
        if found.is_empty() {
            silent.push(case.rule);
        }
    }

    assert!(
        silent.is_empty(),
        "these rules did not fire on their own trigger fixture: {silent:?}"
    );
}

#[test]
fn no_rule_fires_on_its_near_miss() {
    // The half that decides whether anyone keeps the tool switched on.
    let mut noisy = Vec::new();

    for case in CASES {
        let found = run(case, "nearmiss");
        if !found.is_empty() {
            noisy.push(format!(
                "  {} fired {} time(s) on legitimate code:\n{}",
                case.rule,
                found.len(),
                found
                    .iter()
                    .map(|f| format!("      {} — {}", f.title, f.detail))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
    }

    assert!(
        noisy.is_empty(),
        "{} rule(s) fired on their near-miss fixture:\n{}",
        noisy.len(),
        noisy.join("\n")
    );
}

#[test]
fn every_registered_rule_has_both_fixtures() {
    // A rule with no fixture is untested, and would be invisible above.
    let registered: Vec<String> = klew_findings::all_rules()
        .iter()
        .map(|r| r.id().as_str().to_string())
        .collect();

    let mut covered: Vec<String> = CASES.iter().map(|c| c.rule.to_string()).collect();

    // The LOG family reads a log directory, not SAS source, so a `.sas`
    // fixture cannot make one fire. They are covered instead by the log
    // parser's own tests and by `logs_produce_findings` in klew-cli, which
    // runs a real audit against fixtures/logs and asserts LOG001 fires.
    // Listed by name rather than skipped by prefix, so a new rule cannot
    // wander into the exemption by being called LOGxxx.
    covered.extend(["LOG001", "LOG002", "LOG003"].map(String::from));

    let mut missing: Vec<&String> = registered.iter().filter(|r| !covered.contains(r)).collect();
    missing.sort();
    assert!(
        missing.is_empty(),
        "rules with no fixture case: {missing:?}"
    );

    for case in CASES {
        for kind in ["trigger", "nearmiss"] {
            let path = fixture_path(case.rule, kind);
            assert!(
                path.exists(),
                "{} has no {kind} fixture ({})",
                case.rule,
                path.display()
            );
        }
    }
}

#[test]
fn a_trigger_finding_points_at_the_fixture() {
    // Every finding must be openable, and on a one-file fixture that means the
    // span has to land inside it.
    for case in CASES {
        for finding in run(case, "trigger") {
            for span in &finding.locations {
                assert!(
                    span.line_start >= 1 && span.line_end >= span.line_start,
                    "{}: span {}-{} is not a real range",
                    case.rule,
                    span.line_start,
                    span.line_end
                );
            }
        }
    }
}

#[test]
fn a_fully_unused_macro_file_is_called_out_by_name() {
    // R23: the count is not the finding. abc001_study has m_legacy.sas, every
    // macro in it dead, which is a file to retire rather than seven macros to
    // check one at a time.
    let project = common::load("abc001_study");
    let dead = common::only(&common::findings(&project), "DEAD001");

    let card = dead.first().expect("DEAD001 fires on abc001_study");
    let summary = card
        .summary
        .as_deref()
        .expect("an aggregated DEAD001 card carries a summary");

    assert!(
        summary.contains("m_legacy.sas"),
        "the fully dead file must be named: {summary}"
    );
}

#[test]
fn a_partly_used_macro_file_is_not_called_out() {
    // The near miss. m_core.sas has dead macros but is not fully dead, so
    // naming it would send someone to delete a file that is in use.
    let project = common::load("abc001_study");
    let dead = common::only(&common::findings(&project), "DEAD001");

    let summary = dead
        .first()
        .and_then(|c| c.summary.clone())
        .unwrap_or_default();

    assert!(
        !summary.contains("m_core.sas"),
        "a file still in use must not be listed as retirable: {summary}"
    );
}
