//! Deliverables, QC coverage and impact.
//!
//! All three are traversals of the graph that has existed since Phase 4. They
//! are computed here rather than in the viewer so they reach `audit.json`,
//! where a validation document or the next tool along can read them without
//! re-implementing the walk.

use std::collections::{BTreeMap, BTreeSet};

use klew_model::{
    Deliverable, EdgeKind, EntityId, EntityKind, Impact, ProgramRole, QcCoverage, Resolution,
};

use crate::ProjectGraph;

/// How verifiable a resolution is. Lower is worse.
///
/// A chain is only as trustworthy as its weakest link, so comparing on this is
/// how `worst_resolution` is found.
fn certainty(resolution: &Resolution) -> u8 {
    match resolution {
        Resolution::Literal => 3,
        Resolution::ResolvedMacroVar { .. } => 2,
        Resolution::PartiallyResolved { .. } => 1,
        Resolution::Unresolvable { .. } => 0,
    }
}

/// True where the name is known well enough for the link to count as verified.
fn verified(resolution: &Resolution) -> bool {
    certainty(resolution) >= 2
}

/// The provenance path back from a deliverable: milestones only, ordered.
///
/// A milestone is a dataset in a permanent library. `WORK` intermediates are
/// walked *through* but never listed — they are how the study gets from one
/// milestone to the next, not steps a reader needs. Macros and formats are
/// not on the path at all.
///
/// Breadth-first, so `depth` is the true number of steps back and everything
/// at one depth belongs on one line.
fn milestone_chain(graph: &ProjectGraph, from: EntityId) -> Vec<klew_model::ChainLink> {
    let mut chain: Vec<klew_model::ChainLink> = Vec::new();
    let mut seen: BTreeSet<EntityId> = BTreeSet::from([from]);
    let mut frontier: Vec<EntityId> = vec![from];
    let mut depth = 0u32;

    while !frontier.is_empty() && depth < MAX_CHAIN_DEPTH {
        depth += 1;
        let mut next: BTreeSet<(EntityId, EntityId)> = BTreeSet::new();

        for current in &frontier {
            // The programs that write this, and then everything those
            // programs read. A WORK dataset found here is followed but not
            // recorded, so the chain skips over scratch space.
            for writer in graph
                .edges()
                .iter()
                .filter(|e| e.kind == EdgeKind::Writes && e.to == *current)
                .map(|e| e.from)
            {
                for source in graph
                    .edges()
                    .iter()
                    .filter(|e| e.kind == EdgeKind::Reads && e.from == writer)
                    // Scratch it filled itself leads nowhere new: everything
                    // the program read is already here.
                    .filter(|e| !graph.owns_scratch(writer, e.to))
                    .map(|e| e.to)
                {
                    next.insert((source, writer));
                }
            }
        }

        let mut milestones: Vec<EntityId> = Vec::new();
        let mut through: Vec<EntityId> = Vec::new();

        for (entity, via_program) in next {
            if !seen.insert(entity) {
                continue;
            }
            match graph.entity(entity) {
                Some(e) if e.kind == EntityKind::Dataset && is_permanent(e) => {
                    chain.push(klew_model::ChainLink {
                        entity,
                        via_program,
                        depth,
                        stage: klew_model::DataStage::from_library(&e.name),
                    });
                    milestones.push(entity);
                }
                // Scratch or unresolvable: keep walking, do not record.
                Some(e) if e.kind == EntityKind::Dataset => through.push(e.id),
                _ => {}
            }
        }

        // A step that only crossed WORK datasets is not a step the reader
        // counts, so the depth does not advance for it.
        if milestones.is_empty() && !through.is_empty() {
            depth -= 1;
        }
        frontier = milestones.into_iter().chain(through).collect();
    }

    chain
}

/// Where a broken chain stops: the span of the first reference on it that
/// could not be resolved.
///
/// Deterministic — earliest file and line — because "the break is at
/// m_stats.sas:42" must not change between two runs of the same code.
fn break_point(
    graph: &ProjectGraph,
    reachable: &[EntityId],
    output: EntityId,
) -> Option<klew_model::SourceSpan> {
    let on_chain: BTreeSet<EntityId> = reachable.iter().copied().chain([output]).collect();

    graph
        .edges()
        .iter()
        .filter(|e| matches!(e.kind, EdgeKind::Reads | EdgeKind::Writes))
        .filter(|e| on_chain.contains(&e.from) || on_chain.contains(&e.to))
        .filter(|e| !verified(&e.resolution))
        .map(|e| e.at)
        .min_by_key(|span| (span.file.0, span.line_start, span.col_start))
}

/// A chain longer than this is a cycle the traversal has not noticed, or a
/// study deeper than any real one. Bounded so a malformed graph cannot hang.
const MAX_CHAIN_DEPTH: u32 = 64;

/// The provenance of a deliverable as an ordered list of steps, source first.
///
/// Walks backwards from the output: the program that writes it, what that
/// program read, then the programs that write *those*, and so on until a
/// dataset nothing in the project writes. The result is reversed at the end so
/// it reads in the direction the data flows, which is the direction a person
/// describes it in.
///
/// `WORK` datasets are walked through and never listed. Where a `WORK` dataset
/// is the only link between two programs, the *program* is still kept — losing
/// it would break the chain in the picture while the data flows fine in the
/// study (D042).
fn chain_steps(graph: &ProjectGraph, output: EntityId) -> Vec<klew_model::ChainStep> {
    let mut steps: Vec<klew_model::ChainStep> = Vec::new();
    let mut done: BTreeSet<EntityId> = BTreeSet::new();
    let mut targets: Vec<EntityId> = vec![output];

    while let Some(target) = targets.pop() {
        if !done.insert(target) {
            continue;
        }

        for program in writers_of(graph, target) {
            let (mut inputs, broken) = permanent_inputs(graph, program);

            // A program that reads back what it just wrote -- a `proc sort`
            // over its own output, a `%nobs` for a log message -- has not
            // taken that dataset as provenance. Leaving it in makes the step
            // read as though it produced itself.
            inputs.retain(|input| *input != target);

            steps.push(klew_model::ChainStep {
                inputs: inputs.clone(),
                program,
                output: target,
                broken,
            });

            for input in inputs {
                if !done.contains(&input) {
                    targets.push(input);
                }
            }
        }

        if steps.len() >= MAX_CHAIN_DEPTH as usize {
            break;
        }
    }

    // Source first. The walk runs output-first because that is the only end
    // that is known; a reader wants the other order.
    steps.reverse();
    steps
}

/// The programs that write this entity, whether it is a dataset or an output.
fn writers_of(graph: &ProjectGraph, target: EntityId) -> Vec<EntityId> {
    let mut found: Vec<EntityId> = graph
        .edges()
        .iter()
        .filter(|e| matches!(e.kind, EdgeKind::Writes))
        .filter(|e| e.to == target)
        .map(|e| e.from)
        .filter(|from| {
            graph
                .entity(*from)
                .is_some_and(|e| e.kind == EntityKind::Program)
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// What a program read that is worth naming, and the first thing about it that
/// could not be followed.
///
/// Permanent datasets only. A program that reads `WORK.LB_ANL` read something
/// that came from another step in the same program or the one before it, and
/// naming scratch space in a provenance chain is how nineteen-line chains
/// happened.
fn permanent_inputs(
    graph: &ProjectGraph,
    program: EntityId,
) -> (Vec<EntityId>, Option<klew_model::BreakReason>) {
    let mut inputs: Vec<EntityId> = Vec::new();
    let mut broken: Option<klew_model::BreakReason> = None;

    for edge in graph.edges() {
        if edge.kind != EdgeKind::Reads || edge.from != program {
            continue;
        }
        let Some(entity) = graph.entity(edge.to) else {
            continue;
        };
        if entity.kind != EntityKind::Dataset {
            continue;
        }

        if !verified(&edge.resolution) {
            // The first unfollowable input on this step is the one reported.
            // A step with three of them is still one place to go and look.
            if broken.is_none() {
                broken = Some(klew_model::BreakReason {
                    raw_text: raw_of(&edge.resolution, &entity.raw_name),
                    at: edge.at,
                    why: why_of(&edge.resolution),
                });
            }
            continue;
        }

        if is_permanent(entity) && !entity.is_synthetic {
            inputs.push(entity.id);
        }
    }

    inputs.sort();
    inputs.dedup();
    (inputs, broken)
}

fn raw_of(resolution: &Resolution, fallback: &str) -> String {
    match resolution {
        Resolution::Unresolvable { raw_text, .. } => raw_text.clone(),
        Resolution::PartiallyResolved { raw_text, .. } => raw_text.clone(),
        _ => fallback.to_string(),
    }
}

/// Why the name could not be followed, in the terms of the code rather than of
/// the analysis. "set by call symput" is something a programmer can go and
/// look at; "unresolvable reference" is a category.
fn why_of(resolution: &Resolution) -> String {
    match resolution {
        Resolution::Unresolvable { reason, .. } => match reason {
            klew_model::UnresolvableReason::CallSymput => {
                "set by call symput, so the value only exists while the job runs".to_string()
            }
            klew_model::UnresolvableReason::SysfuncComputed => "computed by %sysfunc".to_string(),
            klew_model::UnresolvableReason::ConditionalAssignment => {
                "%let sits inside a %if, so which value applies depends on the run".to_string()
            }
            klew_model::UnresolvableReason::UnknownMacroVariable => {
                "never given a value anywhere Klew can see".to_string()
            }
            _ => "built while the job runs".to_string(),
        },
        Resolution::PartiallyResolved { known_part, .. } => {
            format!("only part of the name is known: {known_part}")
        }
        _ => "could not be followed".to_string(),
    }
}

/// A dataset in a permanent library — not `WORK`, not a scratch name.
///
/// The distinction matters for deliverables: `WORK.AE_COUNTS` disappears at the
/// end of the session and is nobody's product, while `ADAM.ADTTE` is shipped
/// even if no table is built on it.
fn is_permanent(entity: &klew_model::Entity) -> bool {
    // Resolution first. An unresolvable write inside an uncalled macro body
    // gets a placeholder name like `&OUT@MACROS/M_CORE.SAS:42`, which contains
    // a dot — from the `.SAS` — and was being read as a permanent library.
    // Ten macro-internal scratch writes came out as the study's deliverables.
    if !verified(&entity.resolution) {
        return false;
    }
    let name = &entity.name;
    !name.starts_with("WORK.") && name.split_once('.').is_some_and(|(lib, _)| !lib.is_empty())
}

/// Everything the study produces.
///
/// Files that leave SAS: an RTF, a PDF, a figure, a transfer.
///
/// Outputs only. A terminal ADaM dataset ships too, and it is still not a
/// deliverable -- putting `adam.advs` in a list headed "what this study
/// produces" next to `t_14_3_1_ae.rtf` invites a reader to count it as a
/// table. Terminal datasets are reported as datasets (D042).
///
/// `roles` is unused here now and kept in the signature: it is what a rule
/// about which programs may ship an output would need, and changing a public
/// signature twice costs more than an argument.
pub fn deliverables(
    graph: &ProjectGraph,
    _roles: &BTreeMap<EntityId, ProgramRole>,
) -> Vec<Deliverable> {
    let mut out: Vec<Deliverable> = graph
        .entities()
        .iter()
        // Outputs only. A terminal ADaM dataset ships too, and it is still
        // not a deliverable: putting adam.advs in a list headed "what this
        // study produces" next to t_14_3_1_ae.rtf makes a reader count it as
        // a table. Terminal datasets are reported as datasets, where they can
        // be read as what they are (D042).
        .filter(|entity| entity.kind == EntityKind::Output)
        .map(|entity| {
            let chain = graph.lineage_backward(entity.id);

            let programs: Vec<EntityId> = graph
                .edges()
                .iter()
                .filter(|e| e.kind == EdgeKind::Writes && e.to == entity.id)
                .map(|e| e.from)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();

            // The weakest link on the way here — the *data*, not the
            // deliverable's own name.
            //
            // An output file called `"&study_root/tfl/t_ae.rtf"` has a name
            // Klew cannot fully predict, and a data chain that may be literal
            // end to end. Counting the filename here marked clean_study's only
            // deliverable untraceable while every dataset behind it resolved:
            // Klew penalising the one-configurable-root pattern it recommends.
            // The entity carries its own resolution for anyone asking the
            // separate question of which file this is (D034).
            let worst = chain
                .iter()
                .filter_map(|id| graph.entity(*id))
                .map(|e| &e.resolution)
                .chain(
                    // Edge resolutions too: a link can be unresolvable even
                    // where both endpoints resolved, because the reference
                    // that made it was built at run time.
                    graph
                        .edges()
                        .iter()
                        .filter(|e| {
                            // Both endpoints on the chain. `from` alone also
                            // caught every *other* thing a chain program
                            // writes: the LBSHIFT table was reported
                            // untraceable because the same program exports an
                            // unrelated CSV whose path is macro-built.
                            //
                            // The write into the deliverable is excluded with
                            // it, which is correct — that edge carries the
                            // output file's own name, the question separated
                            // out above.
                            matches!(e.kind, EdgeKind::Reads | EdgeKind::Writes)
                                && chain.contains(&e.from)
                                && chain.contains(&e.to)
                        })
                        .map(|e| &e.resolution),
                )
                .min_by_key(|r| certainty(r))
                .cloned()
                .unwrap_or(Resolution::Literal);

            Deliverable {
                output: entity.id,
                programs,
                chain: milestone_chain(graph, entity.id),
                steps: chain_steps(graph, entity.id),
                traceable: verified(&worst),
                break_point: if verified(&worst) {
                    None
                } else {
                    break_point(graph, &chain, entity.id)
                },
                worst_resolution: worst,
            }
        })
        .collect();

    // Shipped files first, then terminal datasets. A study lead's list starts
    // with what leaves the building; a dataset nothing consumes is a question
    // rather than a product, and belongs below them.
    out.sort_by_key(|d| {
        let entity = graph.entity(d.output);
        (
            entity.map(|e| e.kind != EntityKind::Output).unwrap_or(true),
            entity.map(|e| e.name.clone()).unwrap_or_default(),
            d.output.0,
        )
    });
    out
}

/// Which produced datasets have independent checking.
///
/// Two kinds of evidence count. The comparison itself: one side of a
/// `PROC COMPARE` traces back to exactly one production dataset, and the other
/// to something this program rebuilt. Or the rebuild alone: a dataset with the
/// same member name in a different library — `QC.ADSL` against `ADAM.ADSL` —
/// which is what double programming leaves behind when the comparison is done
/// somewhere Klew cannot see.
///
/// Names alone missed `QC.ADTTE_PFS`, which is compared with `ADAM.ADTTE` and
/// not called after it.
///
/// Not "the QC program reads it". A QC program reads the SDTM domains it needs
/// to re-derive from, and counting those marked `SDTM.DM` and `SDTM.EX` as
/// QC'd by a program that only used them as inputs — a false pass on exactly
/// the view where a false pass is worst.
/// Which libraries QC coverage is reported for.
///
/// ADaM by default. SDTM domains are generally not independently double
/// programmed the way analysis datasets are, so reporting five of them as
/// unchecked buries the finding that three ADaM datasets have no QC — which
/// is the sentence a lead takes to a meeting.
///
/// Some shops do QC SDTM. The default is a default, not a claim about how
/// every study is run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QcScope {
    /// Library names, uppercase.
    pub libraries: Vec<String>,
}

impl Default for QcScope {
    fn default() -> Self {
        QcScope {
            libraries: vec!["ADAM".to_string()],
        }
    }
}

pub fn qc_coverage(
    graph: &ProjectGraph,
    roles: &BTreeMap<EntityId, ProgramRole>,
    scope: &QcScope,
) -> Vec<QcCoverage> {
    let in_scope = |name: &str| {
        name.split_once('.').is_some_and(|(library, _)| {
            scope
                .libraries
                .iter()
                .any(|wanted| wanted.eq_ignore_ascii_case(library))
        })
    };

    let qc_programs: BTreeSet<EntityId> = roles
        .iter()
        .filter(|(_, role)| **role == ProgramRole::QC)
        .map(|(id, _)| *id)
        .collect();

    // Datasets a production program writes into a permanent library. A work
    // dataset is not something anyone QCs, and including them would bury the
    // answer under scratch.
    let produced: BTreeSet<EntityId> = graph
        .edges()
        .iter()
        .filter(|e| e.kind == EdgeKind::Writes)
        .filter(|e| {
            roles
                .get(&e.from)
                .is_some_and(|r| *r == ProgramRole::Production)
        })
        .filter_map(|e| graph.entity(e.to))
        .filter(|d| d.kind == EntityKind::Dataset && is_permanent(d))
        .filter(|d| in_scope(&d.name))
        .map(|d| d.id)
        .collect();

    // What each QC program writes, by member name.
    let member = |name: &str| {
        name.split_once('.')
            .map(|(_, member)| member.to_string())
            .unwrap_or_else(|| name.to_string())
    };

    let mut qc_writes: BTreeMap<String, BTreeSet<EntityId>> = BTreeMap::new();
    for edge in graph.edges() {
        if edge.kind != EdgeKind::Writes || !qc_programs.contains(&edge.from) {
            continue;
        }
        if let Some(dataset) = graph.entity(edge.to) {
            if dataset.kind == EntityKind::Dataset && is_permanent(dataset) {
                qc_writes
                    .entry(member(&dataset.name))
                    .or_default()
                    .insert(edge.from);
            }
        }
    }

    let mut compared: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
    for program in &qc_programs {
        for dataset in checked_by(graph, *program, &produced) {
            compared.entry(dataset).or_default().insert(*program);
        }
    }

    produced
        .into_iter()
        .map(|dataset| {
            let name = graph
                .entity(dataset)
                .map(|d| d.name.clone())
                .unwrap_or_default();
            let mut checked: BTreeSet<EntityId> =
                qc_writes.get(&member(&name)).cloned().unwrap_or_default();
            checked.extend(compared.get(&dataset).into_iter().flatten());

            QcCoverage {
                dataset,
                qc_programs: checked.into_iter().collect(),
            }
        })
        .collect()
}

/// The production datasets this program's own comparisons check.
fn checked_by(
    graph: &ProjectGraph,
    program: EntityId,
    produced: &BTreeSet<EntityId>,
) -> BTreeSet<EntityId> {
    let mut comparisons: BTreeMap<(u32, u32, u32), BTreeSet<EntityId>> = BTreeMap::new();
    for edge in graph.edges() {
        if edge.kind != EdgeKind::Reads || edge.from != program {
            continue;
        }
        if let Some(step) = edge.context.as_ref().filter(|c| is_proc(c, "COMPARE")) {
            let at = step.step_span;
            comparisons
                .entry((at.file.0, at.line_start, at.col_start))
                .or_default()
                .insert(edge.to);
        }
    }

    let mut out = BTreeSet::new();
    for sides in comparisons.values() {
        let sides: Vec<Side> = sides
            .iter()
            .map(|dataset| trace_side(graph, program, *dataset))
            .collect();
        let [a, b] = sides.as_slice() else { continue };

        for (production, rebuild) in [(a, b), (b, a)] {
            // Exactly one source, or which dataset was being checked cannot be
            // read from the code. And the rebuild must not contain it, or the
            // dataset is being compared with itself.
            let mut sources = production.sources.iter();
            let (Some(dataset), None) = (sources.next(), sources.next()) else {
                continue;
            };
            if produced.contains(dataset) && rebuild.rebuilt && !rebuild.sources.contains(dataset) {
                out.insert(*dataset);
            }
        }
    }
    out
}

/// One side of a comparison, followed back through this program's own scratch.
struct Side {
    /// The permanent datasets it came from.
    sources: BTreeSet<EntityId>,
    /// Whether this program did more to it than sort it.
    rebuilt: bool,
}

fn trace_side(graph: &ProjectGraph, program: EntityId, dataset: EntityId) -> Side {
    let mut side = Side {
        sources: BTreeSet::new(),
        rebuilt: false,
    };
    let mut seen: BTreeSet<EntityId> = BTreeSet::from([dataset]);
    let mut queue = vec![dataset];

    while let Some(current) = queue.pop() {
        let steps: Vec<&klew_model::StepContext> = graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::Writes && e.from == program && e.to == current)
            .filter_map(|e| e.context.as_ref())
            .collect();
        let built = steps.iter().any(|step| !is_proc(step, "SORT"));
        side.rebuilt |= built;

        if graph.entity(current).is_some_and(is_permanent) {
            // Its own rebuild is where the trail ends: what it was made from is
            // the independent half, not the thing being checked.
            side.sources.insert(current);
            continue;
        }
        for edge in graph.edges() {
            if edge.kind != EdgeKind::Reads || edge.from != program {
                continue;
            }
            let same_step = edge
                .context
                .as_ref()
                .is_some_and(|c| steps.iter().any(|step| step.step_span == c.step_span));
            if same_step && seen.insert(edge.to) {
                queue.push(edge.to);
            }
        }
    }
    side
}

fn is_proc(step: &klew_model::StepContext, name: &str) -> bool {
    matches!(&step.step_kind, klew_model::StepKind::Proc(proc) if proc.eq_ignore_ascii_case(name))
}

/// What breaks if each permanent dataset or deliverable changes.
///
/// Permanent datasets and deliverables only — 34 rows rather than 182 on the
/// realistic fixture, at 10 KB either way, so this is about what is worth
/// asking rather than about size. "What depends on `WORK.AE_COUNTS`" is
/// answered by reading the one program that made it; "what depends on
/// `ADAM.ADSL`" is the question a spec change actually raises.
///
/// The viewer still computes impact for anything on demand. This is the
/// precomputed set that travels in the contract.
pub fn impact(graph: &ProjectGraph) -> Vec<Impact> {
    graph
        .entities()
        .iter()
        .filter(|e| match e.kind {
            EntityKind::Output => true,
            EntityKind::Dataset => is_permanent(e),
            _ => false,
        })
        .map(|entity| {
            let downstream = graph.lineage_forward(entity.id);

            let mut programs = Vec::new();
            let mut outputs = Vec::new();
            let mut datasets = Vec::new();

            for id in downstream {
                let Some(target) = graph.entity(id) else {
                    continue;
                };
                // A placeholder is a real link in the traversal — the walk
                // goes *through* it — but naming it as a thing that would
                // have to be re-run is nonsense. It is not a dataset anyone
                // has.
                if target.is_synthetic {
                    continue;
                }
                match target.kind {
                    EntityKind::Program => programs.push(id),
                    EntityKind::Output => outputs.push(id),
                    EntityKind::Dataset => datasets.push(id),
                    _ => {}
                }
            }

            Impact {
                entity: entity.id,
                downstream_programs: programs,
                downstream_outputs: outputs,
                downstream_datasets: datasets,
            }
        })
        .collect()
}
