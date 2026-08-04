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
/// Two kinds qualify. A file leaving SAS is unambiguous. A dataset in a
/// permanent library that no program here reads is the other: a terminal
/// analysis dataset like ADTTE with no table built on it is still shipped, and
/// leaving it out would hide exactly the chains most likely to be unverifiable
/// — nothing downstream means nothing has ever forced anyone to look.
pub fn deliverables(
    graph: &ProjectGraph,
    roles: &BTreeMap<EntityId, ProgramRole>,
) -> Vec<Deliverable> {
    // Read by a program *other than* one that writes it. A program reading
    // back what it just produced — `%nobs(ds=adam.adtte)` for a log message —
    // does not make that dataset an intermediate, and counting it dropped
    // ADTTE, a genuine terminal deliverable, out of the list entirely.
    let writers: BTreeMap<EntityId, BTreeSet<EntityId>> = graph.edges().iter().fold(
        BTreeMap::new(),
        |mut acc: BTreeMap<EntityId, BTreeSet<EntityId>>, e| {
            if e.kind == EdgeKind::Writes {
                acc.entry(e.to).or_default().insert(e.from);
            }
            acc
        },
    );

    let read_by_someone: BTreeSet<EntityId> = graph
        .edges()
        .iter()
        .filter(|e| e.kind == EdgeKind::Reads)
        .filter(|e| {
            !writers
                .get(&e.to)
                .is_some_and(|who| who.len() == 1 && who.contains(&e.from))
        })
        .map(|e| e.to)
        .collect();

    // A comparison dataset from a QC program, or a snapshot an ad-hoc script
    // left behind, is permanent and unread and is nobody's deliverable. Only
    // what the study's own production and output programs make counts.
    let is_shipped_by = |dataset: EntityId| {
        graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::Writes && e.to == dataset)
            .any(|e| {
                matches!(
                    roles.get(&e.from),
                    Some(ProgramRole::Production) | Some(ProgramRole::Output) | None
                )
            })
    };

    let mut out: Vec<Deliverable> = graph
        .entities()
        .iter()
        .filter(|entity| match entity.kind {
            EntityKind::Output => true,
            EntityKind::Dataset => {
                is_permanent(entity)
                    && !read_by_someone.contains(&entity.id)
                    && is_shipped_by(entity.id)
            }
            _ => false,
        })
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
/// A QC program covers `LIB.MEMBER` when it writes a dataset with the same
/// member name in a different library — `QC.ADSL` against `ADAM.ADSL`. That is
/// what double programming produces, and it is the evidence a reviewer looks
/// for.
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

    produced
        .into_iter()
        .map(|dataset| {
            let name = graph
                .entity(dataset)
                .map(|d| d.name.clone())
                .unwrap_or_default();
            let checked: Vec<EntityId> = qc_writes
                .get(&member(&name))
                .map(|programs| programs.iter().copied().collect())
                .unwrap_or_default();

            QcCoverage {
                dataset,
                qc_programs: checked,
            }
        })
        .collect()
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
