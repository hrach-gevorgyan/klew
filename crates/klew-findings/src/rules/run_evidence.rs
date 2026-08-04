//! Rules about whether a run left the evidence it should have.
//!
//! Everything else in Klew reads code. These read the files *around* the code
//! — the logs a run wrote and the listings it produced — and answer a question
//! the source cannot: can this study show that each of its programs actually
//! ran, and is anything here left over from one that no longer exists?
//!
//! All of them stay silent where Klew was shown no log or output folder. An
//! absent folder means the question was not asked, and reporting every program
//! as unrun on that basis would be the loudest possible way to say nothing.

use std::collections::BTreeSet;

use klew_model::{ArtifactKind, Evidence, FindingCategory, FindingKind, RuleId, Severity};

use crate::{
    context::{AnalysisContext, ProgramView},
    rule::{Draft, DraftBuilder, Rule},
};

/// Whether this study gave Klew anything of this kind to reason about.
///
/// The guard on every rule here. A study with no `logs/` folder is not a study
/// whose programs all failed to run.
fn has_any(context: &AnalysisContext, kind: ArtifactKind) -> bool {
    context.artifacts.iter().any(|a| a.kind == kind)
}

/// Programs that are expected to produce a log of their own.
///
/// Excluded, and each for a different reason:
///
/// * **Setup.** `%include`d by everything and submitted by nothing. Its output
///   appears inside the log of whatever included it.
/// * **Macro libraries.** A file whose every step sits inside a `%macro` runs
///   no steps when submitted — there is nothing for a log to record.
/// * **Files with no steps at all.** A header and a few `%let`s produce a log
///   with nothing in it, and demanding one is pedantry.
fn expects_a_log<'a>(context: &'a AnalysisContext<'a>, program: &ProgramView<'a>) -> bool {
    if context.layout.is_in(program.path, klew_model::Area::Setup) {
        return false;
    }
    if is_macro_library(program) {
        return false;
    }
    has_executable_steps(program)
}

/// True when every step in the file sits inside a `%macro` definition.
///
/// This is the macro-library shape, and it has to be read from block structure
/// rather than from the entity's role: roles are attached when the report is
/// assembled, so a rule reading `entity.role` always sees `None` (D031).
fn is_macro_library(program: &ProgramView) -> bool {
    let top_level_steps = program
        .parsed
        .blocks
        .iter()
        .filter(|block| {
            matches!(
                block.kind,
                klew_sas::BlockKind::DataStep | klew_sas::BlockKind::ProcStep { .. }
            )
        })
        .count();

    let defines_macros = program
        .parsed
        .blocks
        .iter()
        .any(|block| matches!(block.kind, klew_sas::BlockKind::MacroDef { .. }));

    defines_macros && top_level_steps == 0
}

fn has_executable_steps(program: &ProgramView) -> bool {
    program.parsed.blocks.iter().any(|block| {
        matches!(
            block.kind,
            klew_sas::BlockKind::DataStep | klew_sas::BlockKind::ProcStep { .. }
        ) || block.walk().iter().any(|child| {
            matches!(
                child.kind,
                klew_sas::BlockKind::DataStep | klew_sas::BlockKind::ProcStep { .. }
            )
        })
    })
}

/// Whether this program compares two datasets, which is what makes it QC.
///
/// `PROC COMPARE` rather than a folder name or a naming convention: it means
/// the same thing in every organisation, and a rule keyed on convention fires
/// on the studies that happen to share Klew's guess and stays silent on the
/// rest.
fn runs_proc_compare(program: &ProgramView) -> bool {
    program.parsed.blocks.iter().any(
        |block| matches!(&block.kind, klew_sas::BlockKind::ProcStep { name } if name == "COMPARE"),
    )
}

fn artifact_for<'a>(
    context: &'a AnalysisContext<'a>,
    program: &str,
    kind: ArtifactKind,
) -> Option<&'a klew_model::RunArtifact> {
    context
        .artifacts
        .iter()
        .find(|a| a.kind == kind && a.program.as_deref() == Some(program))
}

fn span_of(program: &ProgramView) -> klew_model::SourceSpan {
    program
        .parsed
        .blocks
        .first()
        .map(|b| b.span)
        .unwrap_or(klew_model::SourceSpan {
            file: program.file,
            line_start: 1,
            line_end: 1,
            col_start: 1,
            col_end: 1,
        })
}

/// RUN001 — a program with no log.
pub struct MissingLog;

impl Rule for MissingLog {
    fn id(&self) -> RuleId {
        RuleId::new("RUN001")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "programs with no log"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        if !has_any(context, ArtifactKind::Log) {
            return Vec::new();
        }

        context
            .programs
            .iter()
            .filter(|program| expects_a_log(context, program))
            .filter(|program| artifact_for(context, program.path, ArtifactKind::Log).is_none())
            .filter(|program| !context.is_ignored("RUN001", program.path))
            .map(|program| {
                DraftBuilder::at(
                    span_of(program),
                    Evidence::MissingArtifact {
                        program: program.path.to_string(),
                        what: "log".to_string(),
                    },
                )
                .title(format!("{} has no log", program.path))
                .labelled(program.path.to_string())
                .detail(
                    "Every other program in this study left a log and this one did not. \
                     Either it was never run, or it was run somewhere the logs were not \
                     kept — and from the outside those look the same.",
                )
                .remedy(
                    "Run it in the production session so it leaves a log alongside the \
                     others. If it is not meant to be part of the run, it does not belong \
                     in the production folder.",
                )
                .about(program.entity)
                .build()
            })
            .collect()
    }
}

/// RUN002 — a QC program with no listing.
///
/// `PROC COMPARE` prints what differed to the listing. Without one, the only
/// record of the comparison is a return code nobody kept, and "the QC passed"
/// rests on somebody's memory of watching it.
pub struct MissingListing;

impl Rule for MissingListing {
    fn id(&self) -> RuleId {
        RuleId::new("RUN002")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "comparisons with no listing to show for them"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        if !has_any(context, ArtifactKind::Listing) {
            return Vec::new();
        }

        context
            .programs
            .iter()
            .filter(|program| runs_proc_compare(program))
            .filter(|program| artifact_for(context, program.path, ArtifactKind::Listing).is_none())
            .filter(|program| !context.is_ignored("RUN002", program.path))
            .map(|program| {
                DraftBuilder::at(
                    span_of(program),
                    Evidence::MissingArtifact {
                        program: program.path.to_string(),
                        what: "listing".to_string(),
                    },
                )
                .title(format!("{} compares, and kept no listing", program.path))
                .labelled(program.path.to_string())
                .detail(
                    "PROC COMPARE prints what differed to the listing. Without one, the \
                     only record of what this comparison found is a return code nobody \
                     kept, and the claim that QC passed rests on somebody remembering.",
                )
                .remedy(
                    "Route the listing to a file and keep it with the other QC evidence. \
                     A comparison whose output was not kept cannot be shown to an \
                     auditor, whatever it found on the day.",
                )
                .about(program.entity)
                .build()
            })
            .collect()
    }
}

/// RUN003 — a log or listing belonging to no program.
///
/// The rename case, and the reason it matters is not tidiness. A folder with
/// `10_adam_adsl.log` and `10_adam_adsl_v2.log` in it looks complete, and the
/// one a reviewer opens is whichever sorts first.
pub struct OrphanedArtifact;

impl Rule for OrphanedArtifact {
    fn id(&self) -> RuleId {
        RuleId::new("RUN003")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "logs belonging to no program"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // Logs only. A log is named for the program that wrote it, always —
        // that is the one naming convention SAS itself enforces, so a log with
        // no program means something.
        //
        // Listings and outputs are excluded because their names say nothing
        // about a program. A QC listing is named for the program, a table
        // listing is named for the table, and the two are indistinguishable
        // from the file name: `t_14_3_1_ae.lst` matches no program and is
        // exactly where it should be. Reporting those was this rule's first
        // draft, and it fired on every table listing in the study.
        let orphans: Vec<_> = context
            .artifacts
            .iter()
            .filter(|a| a.kind == ArtifactKind::Log)
            .filter(|a| a.program.is_none())
            .filter(|a| !context.is_ignored("RUN003", &a.path))
            .collect();

        if orphans.is_empty() {
            return Vec::new();
        }

        // Anchored on any program, because the finding is about a file that
        // has none. Every finding carries a span (C5), and the study's first
        // program is the least misleading place to point.
        let Some(anchor) = context.programs.first() else {
            return Vec::new();
        };

        orphans
            .into_iter()
            .map(|artifact| {
                DraftBuilder::at(
                    span_of(anchor),
                    Evidence::OrphanedArtifact {
                        path: artifact.path.clone(),
                        what: artifact.kind.label().to_string(),
                    },
                )
                .title(format!(
                    "{} is a {} for a program that does not exist",
                    artifact.path,
                    artifact.kind.label()
                ))
                .labelled(artifact.path.clone())
                .detail(
                    "No program in this study has that name. Usually the program was \
                     renamed and its old evidence stayed behind, which leaves a folder \
                     that looks complete and holds a log of code nobody can read.",
                )
                .remedy(
                    "Work out which program it belonged to. If it is superseded, remove \
                     it; if it is the only record of a run that mattered, keep it \
                     somewhere it will not be mistaken for current evidence.",
                )
                .build()
            })
            .collect()
    }
}

/// RUN004 — a file that exists and holds nothing.
///
/// Zero bytes, deliberately, rather than "small". A one-line log is a real
/// log. What this catches is the shape a step leaves when it dies before
/// writing anything: a file that is present, so every check that a file
/// exists passes, and empty, so nothing in it is true.
pub struct EmptyArtifact;

impl Rule for EmptyArtifact {
    fn id(&self) -> RuleId {
        RuleId::new("RUN004")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "files that exist and hold nothing"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let empty: Vec<_> = context
            .artifacts
            .iter()
            .filter(|a| a.is_empty())
            .filter(|a| !context.is_ignored("RUN004", &a.path))
            .collect();

        if empty.is_empty() {
            return Vec::new();
        }
        let Some(anchor) = context.programs.first() else {
            return Vec::new();
        };

        empty
            .into_iter()
            .map(|artifact| {
                let at = artifact
                    .program
                    .as_deref()
                    .and_then(|path| context.programs.iter().find(|p| p.path == path))
                    .map(span_of)
                    .unwrap_or_else(|| span_of(anchor));

                DraftBuilder::at(
                    at,
                    Evidence::EmptyArtifact {
                        path: artifact.path.clone(),
                        what: artifact.kind.label().to_string(),
                    },
                )
                .title(format!("{} is empty", artifact.path))
                .labelled(format!("{} — 0 bytes", artifact.path))
                .detail(
                    "The file is there and holds nothing. That is what a step leaves \
                     when it dies before writing: every check that the file exists \
                     passes, and there is nothing in it to be right or wrong.",
                )
                .remedy(
                    "Find the run that produced it and read what happened. An empty \
                     deliverable in an output folder has almost certainly been shipped \
                     to somebody at some point.",
                )
                .build()
            })
            .collect()
    }
}

/// RUN005 — a program file with no code in it.
///
/// The source-side counterpart to RUN004. A `.sas` holding a header, a few
/// comments and nothing else is the shape left when a program is emptied
/// rather than deleted, and the folder still lists it as though it does
/// something.
pub struct EmptyProgram;

impl Rule for EmptyProgram {
    fn id(&self) -> RuleId {
        RuleId::new("RUN005")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "programs with no code in them"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn kind(&self) -> FindingKind {
        FindingKind::Problem
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut seen = BTreeSet::new();

        context
            .programs
            .iter()
            .filter(|program| program.parsed.blocks.is_empty())
            .filter(|program| !context.is_ignored("RUN005", program.path))
            .filter(|program| seen.insert(program.path.to_string()))
            .map(|program| {
                DraftBuilder::at(
                    span_of(program),
                    Evidence::EmptyProgram {
                        program: program.path.to_string(),
                    },
                )
                .title(format!("{} contains no code", program.path))
                .labelled(program.path.to_string())
                .detail(
                    "Comments and blank lines only — no step, no macro, no statement. \
                     The folder lists it as a program and it does nothing.",
                )
                .remedy(
                    "Delete it, or say in the header what it is a placeholder for. A \
                     file that looks like a program and is not costs somebody a read \
                     every time they go looking.",
                )
                .about(program.entity)
                .build()
            })
            .collect()
    }
}
