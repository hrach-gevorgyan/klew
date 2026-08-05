//! Rules about whether a run left the evidence it should have.
//!
//! Everything else in Klew reads code. These read the files *around* the code
//! — the logs a run wrote and the `.lst` files it produced — and answer a question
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
pub(crate) fn is_macro_library(program: &ProgramView) -> bool {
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
pub(crate) fn runs_proc_compare(program: &ProgramView) -> bool {
    program.parsed.blocks.iter().any(
        |block| matches!(&block.kind, klew_sas::BlockKind::ProcStep { name } if name == "COMPARE"),
    )
}

/// The log or `.lst` that belongs to this program.
///
/// Two ways a file can belong to a program, and a study uses whichever its
/// submit method implies:
///
/// * **by stem** — a batch submit leaves `30_qc.log` beside `30_qc.sas`, and
///   nothing in the source says so
/// * **by redirect** — `proc printto log="qc_adsl_run1.log"` names the file in
///   the program itself, and no stem matches
///
/// Only the first was checked. A shop using `printto` got "has no log" and
/// "kept no .lst" on every QC program, both High, with both files sitting
/// in the folder. The redirect is read from the same statement GPP021 already
/// reports.
fn artifact_for<'a>(
    context: &'a AnalysisContext<'a>,
    program: &str,
    kind: ArtifactKind,
) -> Option<&'a klew_model::RunArtifact> {
    if let Some(matched) = context
        .artifacts
        .iter()
        .find(|a| a.kind == kind && a.program.as_deref() == Some(program))
    {
        return Some(matched);
    }

    let view = context.programs.iter().find(|p| p.path == program)?;
    let stream = match kind {
        ArtifactKind::Log => crate::rules::statements::PrintToStream::Log,
        ArtifactKind::Listing => crate::rules::statements::PrintToStream::Print,
        _ => return None,
    };

    let named: Vec<String> = crate::rules::statements::printto_targets(view)
        .into_iter()
        .filter(|target| target.stream == stream && !target.path.is_empty())
        .filter_map(|target| file_stem(&target.path))
        .collect();

    context
        .artifacts
        .iter()
        .find(|a| a.kind == kind && file_stem(&a.path).is_some_and(|stem| named.contains(&stem)))
}

/// Whether this program sends its procedure output to a file of its own.
///
/// `ods listing file="…"` or `proc printto print="…"`. Either one means the
/// programmer arranged to keep the comparison's output, so a missing file is
/// a question about the run rather than about the code.
fn routes_a_listing(program: &ProgramView) -> bool {
    let has_printto = crate::rules::statements::printto_targets(program)
        .into_iter()
        .any(|t| t.stream == crate::rules::statements::PrintToStream::Print && !t.path.is_empty());
    if has_printto {
        return true;
    }

    // `ods listing file = "..."`. Read from the token stream because ODS is a
    // statement rather than a step and never appears as a block.
    let source = &program.lexed.source;
    let tokens = &program.lexed.tokens;
    let significant: Vec<usize> = (0..tokens.len())
        .filter(|i| tokens.get(*i).is_some_and(|t| !t.is_trivia()))
        .collect();

    for (position, index) in significant.iter().enumerate() {
        let Some(token) = tokens.get(*index) else {
            continue;
        };
        if !token.text(source).eq_ignore_ascii_case("ods") {
            continue;
        }
        let next = significant.get(position + 1).and_then(|i| tokens.get(*i));
        if !next.is_some_and(|t| t.text(source).eq_ignore_ascii_case("listing")) {
            continue;
        }
        // `ods listing close;` closes it; `ods listing file="x";` opens one.
        let mut k = position + 2;
        while let Some(t) = significant.get(k).and_then(|i| tokens.get(*i)) {
            let word = t.text(source);
            if word == ";" {
                break;
            }
            if word.eq_ignore_ascii_case("file") {
                return true;
            }
            k += 1;
        }
    }

    false
}

/// Whether any program in the study names this file in a `proc printto`.
fn claimed_by_a_redirect(context: &AnalysisContext, path: &str, kind: ArtifactKind) -> bool {
    let stream = match kind {
        ArtifactKind::Log => crate::rules::statements::PrintToStream::Log,
        ArtifactKind::Listing => crate::rules::statements::PrintToStream::Print,
        _ => return false,
    };
    let Some(stem) = file_stem(path) else {
        return false;
    };

    context.programs.iter().any(|program| {
        crate::rules::statements::printto_targets(program)
            .into_iter()
            .any(|target| {
                target.stream == stream && file_stem(&target.path).is_some_and(|s| s == stem)
            })
    })
}

/// The filename without directories or extension, lowercased.
///
/// Matching on the stem rather than the whole path because the redirect is
/// written against the run's directories (`&outdir/qc.log`) and Klew sees the
/// study's (`logs/qc.log`). The names agree; the paths never do.
fn file_stem(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    (!stem.is_empty()).then(|| stem.to_ascii_lowercase())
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
    fn name(&self) -> &'static str {
        "No .log for this program"
    }
    fn looks_for(&self) -> &'static str {
        "Programs with no log to show they were run, other than setup files and shared code, which produce none"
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

    /// Says so rather than passing. The guard below is right — a study
    /// with no such folder is not a study whose every file is wrong — but
    /// returning nothing made the report print `pass`, which is a claim
    /// this rule never earned.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        (!has_any(context, ArtifactKind::Log)).then(|| "no logs were given — point Klew at the run's log folder with --logs, or place one beside the code".to_string())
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

/// RUN002 — a QC program whose comparison output was not kept.
///
/// A `.lst` is what SAS's LISTING destination writes. It is not a listing in
/// the clinical sense — L 16.2.6 Adverse Events is a listing, a deliverable
/// with one row per record — and this rule is about neither producing nor
/// missing one of those. The wording says `.lst` throughout so a statistical
/// programmer reading the report is never asked to guess which is meant.
///
/// `PROC COMPARE` prints what differed to the `.lst`. Without one, the only
/// record of the comparison is a return code nobody kept, and "the QC passed"
/// rests on somebody's memory of watching it.
pub struct MissingListing;

impl Rule for MissingListing {
    fn id(&self) -> RuleId {
        RuleId::new("RUN002")
    }
    fn name(&self) -> &'static str {
        "PROC COMPARE with no .lst saved"
    }
    fn looks_for(&self) -> &'static str {
        "Checking programs whose comparison output was not saved, so what it found exists nowhere a reviewer can read"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "comparisons whose .lst was not kept"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    /// Says so rather than passing. The guard below is right — a study
    /// with no such folder is not a study whose every file is wrong — but
    /// returning nothing made the report print `pass`, which is a claim
    /// this rule never earned.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        (!has_any(context, ArtifactKind::Listing)).then(|| "no .lst files were found, so there is nothing to check a comparison's output against".to_string())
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
                // Two different situations, and they ask different people for
                // different things. A program with no `ods listing` and no
                // `proc printto print=` never tried to keep the output: the
                // remedy is code. A program that routes one and has no file on
                // disk did its part — the run did not — and telling that
                // programmer to "route the .lst to a file" is advice to add
                // what is already on the screen in front of them.
                let routes_it = routes_a_listing(program);

                DraftBuilder::at(
                    span_of(program),
                    Evidence::MissingArtifact {
                        program: program.path.to_string(),
                        what: ".lst".to_string(),
                    },
                )
                .title(if routes_it {
                    format!("{} routes a .lst and none was kept", program.path)
                } else {
                    format!("{} compares, and kept no .lst", program.path)
                })
                .labelled(program.path.to_string())
                .detail(
                    "PROC COMPARE prints what differed to the .lst it writes. Without one, the \
                     only record of what this comparison found is a return code nobody \
                     kept, and the claim that QC passed rests on somebody remembering.",
                )
                .remedy(if routes_it {
                    "The program routes its output to a file, so this is about the run rather \
                     than the code: either it was not run since the last cut, or the file was \
                     written somewhere that is not kept with the study. Find out which before \
                     the comparison is cited as evidence."
                } else {
                    "Route the .lst to a file and keep it with the other QC evidence. \
                     A comparison whose output was not kept cannot be shown to an \
                     auditor, whatever it found on the day."
                })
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
    fn name(&self) -> &'static str {
        ".log with no matching program"
    }
    fn looks_for(&self) -> &'static str {
        "Run logs named for a program that no longer exists, usually left behind when one was renamed"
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

    /// A log belonging to no program is a question about logs. Given none,
    /// there are no orphans and no answer either.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        (!has_any(context, ArtifactKind::Log)).then(|| {
            "no logs were given — point Klew at the run's log folder with --logs".to_string()
        })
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
            // The other half of the redirect. A log named by `proc printto`
            // matches no program's stem and so arrives here with no owner,
            // which is precisely not an orphan — a program in this study
            // asked for that name. Reporting it said "a log for a program
            // that does not exist" about a log whose program is three lines
            // above the statement that named it.
            .filter(|a| !claimed_by_a_redirect(context, &a.path, ArtifactKind::Log))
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
    fn name(&self) -> &'static str {
        "Output file is 0 KB"
    }
    fn looks_for(&self) -> &'static str {
        "Logs, listings or results of zero size, which pass every check that the file is there"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "empty files"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::Critical
    }

    /// No files from a run at all is not the same as no empty ones.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        context
            .artifacts
            .is_empty()
            .then(|| "no files from a run were found, so there was nothing to measure".to_string())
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
                let at = owning_program(context, artifact)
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

/// Whether Klew worked out this name well enough to look for a file with it.
///
/// A partially-resolved name is not enough: knowing the deliverable ends in
/// `_ae` does not say what to look for in the folder.
fn resolvable(resolution: &klew_model::Resolution) -> bool {
    matches!(
        resolution,
        klew_model::Resolution::Literal | klew_model::Resolution::ResolvedMacroVar { .. }
    )
}

/// The comparable form of a deliverable's name or a file's name.
///
/// Case is dropped, and so is a trailing extension. The extension has to go
/// because the two sides disagree about it more often than not: a program says
/// `%export_transfer(file=adsl)` and writes a `.csv`, the folder holds
/// `adsl.xpt` because the transfer spec asked for one, and both are talking
/// about the same deliverable. A rule that treated that as a mismatch would
/// report the one thing here that is working.
/// The program a file on disk belongs to.
///
/// `artifact.program` is set when the filename matches a program's stem, which
/// covers logs and QC listings. It is empty for a listing named after the
/// *output* rather than the program — `t_14_3_5_lbshift.lst` — and the report
/// used to fall back to the first program in the study, which put "this
/// listing is empty" against `config/study_formats.sas:7` with seven lines of
/// `proc format` printed underneath as though they were the cause.
///
/// The graph has the answer: find the Output entity the file is named after,
/// then whoever writes it.
fn owning_program<'a>(
    context: &'a AnalysisContext,
    artifact: &klew_model::RunArtifact,
) -> Option<&'a ProgramView<'a>> {
    if let Some(path) = artifact.program.as_deref() {
        if let Some(view) = context.programs.iter().find(|p| p.path == path) {
            return Some(view);
        }
    }

    let key = deliverable_key(&artifact.path);
    let output =
        context.graph.entities().iter().find(|e| {
            e.kind == klew_model::EntityKind::Output && deliverable_key(&e.name) == key
        })?;

    let writer = context
        .graph
        .edges()
        .iter()
        .find(|e| e.to == output.id && e.kind == klew_model::EdgeKind::Writes)?;

    context.programs.iter().find(|p| p.entity == writer.from)
}

fn deliverable_key(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = match name.rsplit_once('.') {
        // Only a recognised extension is stripped. `T_14_3_5_LBSHIFT` has no
        // extension, and `L_16_2_4_2_CM` must not lose its `_2_CM`.
        Some((base, ext)) if klew_model::ArtifactKind::from_extension(ext).is_some() => base,
        _ => name,
    };
    stem.to_ascii_lowercase()
}

/// RUN006 — a deliverable the code produces, with no file to show for it.
pub struct MissingDeliverable;

impl Rule for MissingDeliverable {
    fn id(&self) -> RuleId {
        RuleId::new("RUN006")
    }
    fn name(&self) -> &'static str {
        "Output named in the code is not in the output folder"
    }
    fn looks_for(&self) -> &'static str {
        "Files a program writes which are absent from the output folder"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "deliverables with no file in the output folder"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::Critical
    }

    /// Says so rather than passing. The guard below is right — a study
    /// with no such folder is not a study whose every file is wrong — but
    /// returning nothing made the report print `pass`, which is a claim
    /// this rule never earned.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        (!has_any(context, ArtifactKind::Output)).then(|| "no files were found in the output folder, so there is nothing to compare the code's deliverables against".to_string())
    }
    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        if !has_any(context, ArtifactKind::Output) {
            return Vec::new();
        }

        let present: BTreeSet<String> = context
            .artifacts
            .iter()
            .filter(|a| a.kind == ArtifactKind::Output)
            .map(|a| deliverable_key(&a.path))
            .collect();

        context
            .graph
            .entities()
            .iter()
            .filter(|entity| entity.kind == klew_model::EntityKind::Output)
            .filter(|entity| !entity.is_synthetic)
            // A name Klew could not work out cannot be looked for. TRACE001
            // reports that, and claiming the file is missing on top of it
            // would be asserting something Klew does not know.
            .filter(|entity| resolvable(&entity.resolution))
            // A file written outside the study is not a deliverable of it. A
            // `proc export` to `C:\temp\…` or to a partner's FTP share is a
            // one-off dump, and reporting it as "produced, and not in the
            // output folder" asks somebody to put a scratch file into the
            // submission. HARD001 already reports that path, correctly, as a
            // location that works on one machine.
            .filter(|entity| !crate::rules::traceability::leaves_the_study(&entity.raw_name))
            .filter(|entity| !present.contains(&deliverable_key(&entity.name)))
            .filter(|entity| !context.is_ignored("RUN006", &entity.name))
            .filter_map(|entity| {
                let at = entity.defined_at.or_else(|| {
                    context
                        .graph
                        .edges()
                        .iter()
                        .find(|e| e.to == entity.id)
                        .map(|e| e.at)
                })?;

                Some(
                    DraftBuilder::at(
                        at,
                        Evidence::MissingArtifact {
                            program: entity.name.clone(),
                            what: "output file".to_string(),
                        },
                    )
                    .title(format!("{} was produced, and is not there", entity.name))
                    .labelled(entity.name.clone())
                    .detail(
                        "A program in this study writes this deliverable and no file of \
                         that name is in the output folder. Either the program did not \
                         run, or it ran and wrote somewhere else — and the shell it \
                         belongs to is missing from what ships either way.",
                    )
                    .remedy(
                        "Check whether the program ran and where it wrote. A deliverable \
                         named in the code and absent from the folder is the one gap \
                         nobody notices until the reviewer asks for it.",
                    )
                    .about(entity.id)
                    .build(),
                )
            })
            .collect()
    }
}

/// RUN007 — a file in the output folder that nothing in this study builds.
///
/// Info, and worded as a question. Output folders legitimately hold things no
/// program here produced: the compiled CSR, a define.xml, a cover letter, a
/// figure drawn by hand. This cannot tell those from a table whose program was
/// deleted, and it says so rather than guessing.
pub struct UnexplainedOutput;

impl Rule for UnexplainedOutput {
    fn id(&self) -> RuleId {
        RuleId::new("RUN007")
    }
    fn name(&self) -> &'static str {
        "File on disk that no program creates"
    }
    fn looks_for(&self) -> &'static str {
        "Results in the output folder that no program here produces, which may come from elsewhere or be left over"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "files in the output folder nothing here builds"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn kind(&self) -> FindingKind {
        FindingKind::Limitation
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    /// Says so rather than passing. The guard below is right — a study
    /// with no such folder is not a study whose every file is wrong — but
    /// returning nothing made the report print `pass`, which is a claim
    /// this rule never earned.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        (!has_any(context, ArtifactKind::Output)).then(|| "no files were found in the output folder, so there is nothing to compare the code's deliverables against".to_string())
    }
    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        if !has_any(context, ArtifactKind::Output) {
            return Vec::new();
        }

        let declared: BTreeSet<String> = context
            .graph
            .entities()
            .iter()
            .filter(|entity| entity.kind == klew_model::EntityKind::Output)
            .map(|entity| deliverable_key(&entity.name))
            .collect();

        // Deliverables whose name Klew could not work out. Any file here might
        // be one of theirs, and the caveat on each finding says so.
        //
        // Going silent on the whole study instead was this rule's first draft.
        // Nearly every study routes at least one deliverable through a wrapper
        // that builds the name, so a blanket guard made the rule fire on
        // almost nothing — and a rule that is quiet because it gave up is
        // worse than one that reports with its limits attached, because only
        // the second tells the reader which of the two it is doing.
        let unresolved = context
            .graph
            .entities()
            .iter()
            .filter(|entity| entity.kind == klew_model::EntityKind::Output)
            .filter(|entity| !resolvable(&entity.resolution))
            .count();

        let unexplained: Vec<_> = context
            .artifacts
            .iter()
            .filter(|a| a.kind == ArtifactKind::Output)
            .filter(|a| !declared.contains(&deliverable_key(&a.path)))
            .filter(|a| !context.is_ignored("RUN007", &a.path))
            .collect();

        if unexplained.is_empty() {
            return Vec::new();
        }
        let Some(anchor) = context.programs.first() else {
            return Vec::new();
        };

        unexplained
            .into_iter()
            .map(|artifact| {
                DraftBuilder::at(
                    span_of(anchor),
                    Evidence::OrphanedArtifact {
                        path: artifact.path.clone(),
                        what: "output".to_string(),
                    },
                )
                .title(format!("Nothing in this study builds {}", artifact.path))
                .labelled(artifact.path.clone())
                .detail(if unresolved == 0 {
                    "The file is in the output folder and no program here writes a \
                     deliverable of that name. That is ordinary for a compiled report \
                     or anything assembled by hand, and it is also what a table left \
                     behind by a deleted program looks like."
                        .to_string()
                } else {
                    format!(
                        "The file is in the output folder and no program here writes a \
                         deliverable of that name. Note that {unresolved} deliverable \
                         name(s) in this study are built while the job runs and could \
                         not be read, so this file may well be one of theirs."
                    )
                })
                .remedy(
                    "Worth one look to say which it is. If it is built elsewhere, that is \
                     the answer and nothing needs doing; if nobody can say where it came \
                     from, it should not be shipping.",
                )
                .build()
            })
            .collect()
    }
}
