//! Rules about the driver — the program that runs the study.
//!
//! A driver's `%include` list is a hand-maintained execution order sitting
//! next to a dependency order Klew can compute. Nobody reviews the driver;
//! people review the programs. So an ordering mistake there survives review,
//! and on a clean run it produces wrong numbers with nothing in the log to
//! blame.

use std::collections::{BTreeMap, BTreeSet};

use klew_model::{EdgeKind, EntityId, EntityKind, Evidence, FindingCategory, RuleId, Severity};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// A driver includes at least this many other programs.
const MIN_INCLUDES_FOR_DRIVER: usize = 2;

/// The programs a driver includes, in the order it includes them.
///
/// **What makes a program a driver**: it includes two or more other programs
/// and creates no data of its own. The second half is what does the work.
/// Counting includes alone classified every program in a well-structured study
/// as a driver — they each include a setup file and a macro library, which is
/// good practice, not orchestration. `clean_study` caught this: two ordinary
/// ADaM programs were named drivers and every other program in the study was
/// then reported as unreachable.
///
/// A program that produces a dataset is doing the study's work. A program that
/// only pulls other programs in and produces nothing is running them.
fn driver_steps(context: &AnalysisContext) -> BTreeMap<EntityId, Vec<EntityId>> {
    let mut by_driver: BTreeMap<EntityId, Vec<(u32, EntityId)>> = BTreeMap::new();

    for edge in context.graph.edges() {
        if edge.kind != EdgeKind::Includes {
            continue;
        }
        let Some(target) = context.graph.entity(edge.to) else {
            continue;
        };
        // An include of something outside the project has no order to check.
        if target.kind != EntityKind::Program {
            continue;
        }
        by_driver
            .entry(edge.from)
            .or_default()
            .push((edge.at.line_start, edge.to));
    }

    by_driver
        .into_iter()
        .filter(|(_, steps)| steps.len() >= MIN_INCLUDES_FOR_DRIVER)
        .filter(|(candidate, _)| !derives_data_itself(context, *candidate))
        .map(|(driver, mut steps)| {
            // Source order is execution order.
            steps.sort_by_key(|(line, id)| (*line, id.0));
            steps.dedup_by_key(|(_, id)| *id);
            (driver, steps.into_iter().map(|(_, id)| id).collect())
        })
        .collect()
}

fn reads_of(context: &AnalysisContext, program: EntityId) -> BTreeSet<EntityId> {
    context
        .graph
        .edges()
        .iter()
        .filter(|e| e.kind == EdgeKind::Reads && e.from == program)
        .map(|e| e.to)
        .collect()
}

/// Whether this program derives data in its own code, as opposed to
/// orchestrating programs and macros that do.
///
/// The distinction the driver test needs. `writes_of` below is the right
/// answer for run order — a step that writes through a macro really does write
/// that dataset, and the wave it belongs to depends on it — but it is the
/// wrong answer here: calling `%build_adsl()` for each dataset is what a great
/// many drivers do, and it made them look like derivation programs.
///
/// Before `via_macro` existed there was no way to tell, so a driver that
/// called one macro was not recognised as a driver at all, and DEAD004 and the
/// run-order card went quiet for the whole study.
fn derives_data_itself(context: &AnalysisContext, program: EntityId) -> bool {
    context.graph.edges().iter().any(|edge| {
        edge.kind == EdgeKind::Writes
            && edge.from == program
            // A write with no step context at all counts as the program's own:
            // the absence says nothing about a macro, and treating unknown as
            // "came from a macro" would let a derivation program pass itself
            // off as a driver.
            //
            // Written out rather than `is_none_or`, which is Rust 1.82 and the
            // MSRV here is 1.75.
            && match &edge.context {
                Some(step) => step.via_macro.is_none(),
                None => true,
            }
    })
}

fn writes_of(context: &AnalysisContext, program: EntityId) -> BTreeSet<EntityId> {
    context
        .graph
        .edges()
        .iter()
        .filter(|e| e.kind == EdgeKind::Writes && e.from == program)
        .map(|e| e.to)
        .collect()
}

/// RISK006 — the driver runs a program before its input exists.
pub struct DriverOrder;

impl Rule for DriverOrder {
    fn id(&self) -> RuleId {
        RuleId::new("RISK006")
    }
    fn name(&self) -> &'static str {
        "Program ran before the dataset it reads was created"
    }
    fn looks_for(&self) -> &'static str {
        "A driver that runs a program before the one that builds the data it reads"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        // The highest Klew has, and the only rule that earns it: this is the
        // one finding that means the numbers being shipped may be wrong.
        Severity::Critical
    }

    /// This rule reads an order out of a driver. Without one there is no
    /// order to read, and the answer is not "the order is fine".
    ///
    /// A study run from a shell script, from an interactive submit, or whose
    /// driver also builds a dataset has no driver Klew can recognise — and
    /// those are the studies least likely to be running in a controlled
    /// order, so a silent pass was worst exactly where it mattered most.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        driver_steps(context).is_empty().then(|| {
            format!(
                "no driver found — Klew needs a program with at least {MIN_INCLUDES_FOR_DRIVER} %includes that writes no data of its own, and this study has none"
            )
        })
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for (driver, steps) in driver_steps(context) {
            let position: BTreeMap<EntityId, usize> = steps
                .iter()
                .enumerate()
                .map(|(index, id)| (*id, index))
                .collect();

            let reads: BTreeMap<EntityId, BTreeSet<EntityId>> =
                steps.iter().map(|p| (*p, reads_of(context, *p))).collect();
            let writes: BTreeMap<EntityId, BTreeSet<EntityId>> =
                steps.iter().map(|p| (*p, writes_of(context, *p))).collect();

            // Reported once per (reader, dataset): a driver with one misplaced
            // program should produce one finding, not one per step after it.
            let mut seen: BTreeSet<(EntityId, EntityId)> = BTreeSet::new();

            for reader in &steps {
                let Some(reader_position) = position.get(reader).copied() else {
                    continue;
                };

                for dataset in reads.get(reader).into_iter().flatten() {
                    // A program that builds the dataset itself is self-
                    // contained; Klew does not know statement order within a
                    // program well enough to say otherwise, and guessing here
                    // would fire on ordinary code.
                    if writes.get(reader).is_some_and(|w| w.contains(dataset)) {
                        continue;
                    }

                    let earlier_writer = steps.iter().any(|p| {
                        position.get(p).copied().unwrap_or(usize::MAX) < reader_position
                            && writes.get(p).is_some_and(|w| w.contains(dataset))
                    });
                    // Something earlier already made it. Whether a later step
                    // rebuilds it is a different question, and a legitimate
                    // pattern.
                    if earlier_writer {
                        continue;
                    }

                    let later_writer = steps
                        .iter()
                        .filter(|p| {
                            position.get(*p).copied().unwrap_or(0) > reader_position
                                && writes.get(*p).is_some_and(|w| w.contains(dataset))
                        })
                        .min_by_key(|p| position.get(*p).copied().unwrap_or(usize::MAX))
                        .copied();

                    // No writer anywhere in the driver means the dataset comes
                    // from outside the study, which is TRACE004's business and
                    // entirely normal.
                    let Some(writer) = later_writer else {
                        continue;
                    };
                    if !seen.insert((*reader, *dataset)) {
                        continue;
                    }

                    let writer_position = position.get(&writer).copied().unwrap_or(0);
                    let driver_path = context.display_name(driver);
                    let reader_name = context.display_name(*reader);
                    let writer_name = context.display_name(writer);
                    let dataset_name = context.display_name(*dataset);

                    // Point at the `%include` line in the driver: that is the
                    // line someone has to move.
                    let span = context
                        .graph
                        .edges()
                        .iter()
                        .find(|e| {
                            e.kind == EdgeKind::Includes && e.from == driver && e.to == *reader
                        })
                        .map(|e| e.at);
                    let Some(span) = span else { continue };

                    drafts.push(
                        DraftBuilder::at(
                            span,
                            Evidence::DriverOrderViolation {
                                driver,
                                reader: *reader,
                                reader_position: reader_position as u32 + 1,
                                writer,
                                writer_position: writer_position as u32 + 1,
                                dataset: *dataset,
                            },
                        )
                        .title(format!(
                            "{driver_path} runs {reader_name} before the program that creates \
                             {dataset_name}"
                        ))
                        .detail(format!(
                            "In {driver_path}, {reader_name} is step {} and {writer_name} is \
                             step {}. But {reader_name} reads {dataset_name}, which \
                             {writer_name} creates. On a clean run the data is not there yet. \
                             The dangerous case is not the one that fails — it is the one \
                             where a previous run left a copy behind, so the step succeeds \
                             using last week's data and nothing in the log says so.",
                            reader_position + 1,
                            writer_position + 1
                        ))
                        .remedy(format!(
                            "Move the %include for {writer_name} above {reader_name} in \
                             {driver_path}, then re-run the whole study from a clean session \
                             and reconcile anything downstream of {dataset_name}."
                        ))
                        .about(driver)
                        .about(*reader)
                        .about(writer)
                        .about(*dataset)
                        .build(),
                    );
                }
            }
        }

        drafts
    }
}

/// DEAD004 — a program no driver runs.
pub struct UnreachableProgram;

impl Rule for UnreachableProgram {
    fn id(&self) -> RuleId {
        RuleId::new("DEAD004")
    }
    fn name(&self) -> &'static str {
        "Program nothing calls and nothing runs"
    }
    fn looks_for(&self) -> &'static str {
        "Programs no driver reaches, so whatever they produce is from whenever somebody last ran them by hand"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "programs nothing runs"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        // A question, not a defect: a program can legitimately be run by hand,
        // or by a driver that uses `call execute` and is therefore invisible.
        Severity::Low
    }

    /// Which programs nothing runs is a question about a driver. Without
    /// one, every program in the study is unreached and none of them is a
    /// finding — so the rule returned nothing, and the report called it a
    /// pass.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        driver_steps(context)
            .is_empty()
            .then(|| "no driver found, so there is nothing to be left out of".to_string())
    }
    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let drivers = driver_steps(context);
        // With no driver at all there is nothing to be absent from, and every
        // program in the study would be reported.
        if drivers.is_empty() {
            return Vec::new();
        }

        // Everything a driver reaches, transitively: a program included by an
        // included program is still part of the run.
        let mut reachable: BTreeSet<EntityId> = BTreeSet::new();
        let mut queue: Vec<EntityId> = drivers.keys().copied().collect();
        reachable.extend(queue.iter().copied());

        while let Some(current) = queue.pop() {
            for edge in context.graph.edges() {
                if edge.kind != EdgeKind::Includes || edge.from != current {
                    continue;
                }
                if reachable.insert(edge.to) {
                    queue.push(edge.to);
                }
            }
        }

        let driver_names: Vec<String> =
            drivers.keys().map(|id| context.display_name(*id)).collect();
        let driver_ids: Vec<EntityId> = drivers.keys().copied().collect();

        context
            .programs
            .iter()
            .filter(|program| !reachable.contains(&program.entity))
            // A macro library is `%include`d, never run, so no driver reaches
            // it and none should. "Nothing runs macros/m_legacy.sas" is true
            // and means nothing — and it was a second row about a file
            // DEAD001 had already covered better, with a summary naming the
            // whole file as retirable. Same helper RUN001 uses to decide a
            // file has nothing for a log to record.
            .filter(|program| !crate::rules::run_evidence::is_macro_library(program))
            .filter(|program| !context.is_ignored("DEAD004", program.path))
            .filter_map(|program| {
                let span = crate::rules::risk::first_span_of(context, program.file)?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::UnreachableProgram {
                            drivers: driver_ids.clone(),
                        },
                    )
                    .title(format!("Nothing runs {}", program.path))
                    .labelled(program.path.to_string())
                    .detail(format!(
                        "Not reached from {}, directly or through anything it includes. Fine \
                         for a one-off; not fine if it was meant to be in the production run, \
                         because then a deliverable is quietly missing.",
                        driver_names.join(" or ")
                    ))
                    .remedy(
                        "Decide which it is. If it belongs in the run, add it to the driver in \
                         the right place. If it does not, move it out of the programs folder \
                         so the next person does not have to work this out again.",
                    )
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}
