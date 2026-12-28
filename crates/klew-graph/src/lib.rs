//! Graph construction, lineage and traversal.
//!
//! Consumes `ParsedFile` and nothing else, which is what lets it be tested
//! against hand-written facts without running the parser.
//!
//! The correctness risk here differs from the parser's. A parser bug produces
//! a diagnostic or a crash; a graph bug produces a picture that is quietly
//! wrong — a dataset split into two nodes because a name normalized
//! inconsistently, or a lineage chain that stops one step short. Nothing about
//! the output looks broken. Hence the hand-authored expected graphs.

mod build;
mod entities;
mod product;
mod roles;

pub use build::{build, describe_context, ProgramInput};
pub use product::{deliverables, impact, qc_coverage, QcScope};
pub use roles::{classify, is_driver, ProgramFacts, RoleConfig, MIN_INCLUDES_FOR_DRIVER};
// Include resolution is SAS semantics, so it lives in klew-sas and is
// re-exported here for callers that only depend on the graph.
pub use klew_sas::{include_matches, normalize_path};

use std::collections::{BTreeSet, HashMap, HashSet};

use klew_model::{Edge, EdgeKind, Entity, EntityId, EntityKind, ParseDiagnostic, Resolution};
use petgraph::{
    algo::{tarjan_scc, toposort},
    graph::{DiGraph, NodeIndex},
    Direction,
};

/// The answer to "what do I re-run, and in what order?".
///
/// Every program appears exactly once, across `waves` and `undetermined`
/// together. This is a re-run list, so a program silently missing from it is
/// the worst failure the type can have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOrder {
    /// Programs grouped into dependency levels. Everything in a wave can run
    /// in any order once the previous waves have finished.
    pub waves: Vec<Vec<EntityId>>,
    /// Programs whose position cannot be determined because they are part of
    /// a dependency cycle. Reported rather than given an invented order.
    pub undetermined: Vec<EntityId>,
}

#[derive(Debug)]
pub struct ProjectGraph {
    entities: Vec<Entity>,
    edges: Vec<Edge>,
    diagnostics: Vec<ParseDiagnostic>,
    graph: DiGraph<EntityId, EdgeKind>,
    nodes: HashMap<EntityId, NodeIndex>,
    /// (program, `WORK` dataset) pairs where the program filled the dataset
    /// itself before every read of it. See [`own_scratch`].
    own_scratch: HashSet<(EntityId, EntityId)>,
}

/// The `WORK` datasets each program provably takes from nobody else.
///
/// Datasets are one entity per name, which is right for `SDTM.DM` and wrong for
/// `WORK.TEMP`: two programs using that name usually share nothing but a
/// habit. Followed as a hand-off, it put SDTM.AE downstream of ADAM.ADSL.
///
/// Only a certain case counts, because the opposite mistake is worse: a link
/// wrongly dropped leaves a program off a re-run list. So the write has to be in
/// the same file, in an earlier step, and outside any macro, where text order is
/// not run order. A pair qualifies only if every one of its reads does.
fn own_scratch(entities: &[Entity], edges: &[Edge]) -> HashSet<(EntityId, EntityId)> {
    let is_work = |id: EntityId| {
        entities
            .get(id.0 as usize)
            .is_some_and(|e| e.kind == EntityKind::Dataset && e.name.starts_with("WORK."))
    };
    let mut writes: HashMap<(EntityId, EntityId), Vec<&Edge>> = HashMap::new();
    for edge in edges {
        if edge.kind == EdgeKind::Writes && is_work(edge.to) {
            writes.entry((edge.from, edge.to)).or_default().push(edge);
        }
    }

    let mut own = HashSet::new();
    let mut shared = HashSet::new();
    for read in edges {
        if read.kind != EdgeKind::Reads || !is_work(read.to) {
            continue;
        }
        let pair = (read.from, read.to);
        let filled_first = writes
            .get(&pair)
            .is_some_and(|all| all.iter().any(|write| runs_before(write, read)));
        if filled_first {
            own.insert(pair);
        } else {
            shared.insert(pair);
        }
    }
    own.retain(|pair| !shared.contains(pair));
    own
}

/// Whether one step certainly finishes before another starts.
fn runs_before(first: &Edge, second: &Edge) -> bool {
    let (Some(a), Some(b)) = (&first.context, &second.context) else {
        return false;
    };
    a.via_macro.is_none()
        && b.via_macro.is_none()
        && a.step_span.file == b.step_span.file
        && (a.step_span.line_end, a.step_span.col_end)
            <= (b.step_span.line_start, b.step_span.col_start)
}

impl ProjectGraph {
    pub(crate) fn assemble(
        entities: Vec<Entity>,
        edges: Vec<Edge>,
        diagnostics: Vec<ParseDiagnostic>,
    ) -> Self {
        let mut graph = DiGraph::new();
        let mut nodes = HashMap::new();

        for entity in &entities {
            nodes.insert(entity.id, graph.add_node(entity.id));
        }
        // The internal graph is a *dependency* graph: an edge X -> Y means X
        // depends on Y. Every model edge already points that way except
        // Writes, where the dataset depends on the program that produces it.
        //
        // Without the flip the graph is bipartite — all edges run
        // program -> dataset — so a data-flow cycle cannot exist in it and
        // tarjan_scc would only ever find circular includes. Two programs that
        // each read what the other writes is a real and reportable cycle.
        // A program that writes a dataset and then reads it back — `data x;`
        // followed by `proc sort data=x;` — depends on nothing external. Left
        // in, that pattern is a two-node cycle in every competently written
        // program, and RISK003 becomes noise.
        let produces: HashSet<(EntityId, EntityId)> = edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Writes)
            .map(|e| (e.from, e.to))
            .collect();

        for edge in &edges {
            if edge.kind == EdgeKind::Reads && produces.contains(&(edge.from, edge.to)) {
                continue;
            }
            let (tail, head) = match edge.kind {
                EdgeKind::Writes => (edge.to, edge.from),
                _ => (edge.from, edge.to),
            };
            if let (Some(tail), Some(head)) = (nodes.get(&tail), nodes.get(&head)) {
                graph.add_edge(*tail, *head, edge.kind);
            }
        }

        ProjectGraph {
            own_scratch: own_scratch(&entities, &edges),
            entities,
            edges,
            diagnostics,
            graph,
            nodes,
        }
    }

    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    pub fn diagnostics(&self) -> &[ParseDiagnostic] {
        &self.diagnostics
    }

    pub fn entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(id.0 as usize)
    }

    pub fn find(&self, kind: EntityKind, name: &str) -> Option<&Entity> {
        self.entities
            .iter()
            .find(|e| e.kind == kind && e.name == name)
    }

    /// How many distinct entities depend on this one — the readers of a
    /// dataset, the callers of a macro. This is what RISK001 thresholds on.
    pub fn fan_in(&self, id: EntityId) -> u32 {
        self.dependents(id).len() as u32
    }

    /// How many distinct entities this one depends on.
    pub fn fan_out(&self, id: EntityId) -> u32 {
        self.dependencies(id).len() as u32
    }

    /// Entities that depend on this one.
    pub fn dependents(&self, id: EntityId) -> BTreeSet<EntityId> {
        self.neighbours(id, Direction::Incoming)
    }

    /// Entities this one depends on.
    pub fn dependencies(&self, id: EntityId) -> BTreeSet<EntityId> {
        self.neighbours(id, Direction::Outgoing)
    }

    fn neighbours(&self, id: EntityId, direction: Direction) -> BTreeSet<EntityId> {
        let Some(node) = self.nodes.get(&id) else {
            return BTreeSet::new();
        };
        self.graph
            .neighbors_directed(*node, direction)
            .filter_map(|n| self.graph.node_weight(n).copied())
            .collect()
    }

    /// Everything that feeds this dataset, transitively: the programs that
    /// write it, the datasets those programs read, and so on back to the raw
    /// inputs.
    pub fn lineage_backward(&self, id: EntityId) -> Vec<EntityId> {
        self.trace(id, false)
    }

    /// Everything downstream of this dataset — what breaks if it changes.
    pub fn lineage_forward(&self, id: EntityId) -> Vec<EntityId> {
        self.trace(id, true)
    }

    /// Whether this program fills this `WORK` dataset itself before reading it,
    /// so that another program using the same name is a coincidence.
    pub(crate) fn owns_scratch(&self, program: EntityId, dataset: EntityId) -> bool {
        self.own_scratch.contains(&(program, dataset))
    }

    /// Walks read and write edges only. Visited nodes are never re-entered, so
    /// a study whose programs feed each other in a loop terminates rather than
    /// hanging the tool.
    fn trace(&self, start: EntityId, forward: bool) -> Vec<EntityId> {
        let mut seen: HashSet<EntityId> = HashSet::from([start]);
        let mut listed: HashSet<EntityId> = HashSet::from([start]);
        let mut queue = vec![start];
        let mut out = Vec::new();

        while let Some(current) = queue.pop() {
            for edge in &self.edges {
                // Backward from a dataset: the programs that write it, then
                // what those programs read. Forward is the mirror image.
                let next = match (forward, edge.kind) {
                    (false, EdgeKind::Writes) if edge.to == current => Some(edge.from),
                    (false, EdgeKind::Reads) if edge.from == current => Some(edge.to),
                    (true, EdgeKind::Reads) if edge.to == current => Some(edge.from),
                    (true, EdgeKind::Writes) if edge.from == current => Some(edge.to),
                    _ => None,
                };

                let Some(next) = next else { continue };

                // A program that filled this scratch dataset itself got nothing
                // through it from anybody else. Asked about the scratch dataset
                // directly, every program using the name is the answer.
                if edge.kind == EdgeKind::Reads && self.owns_scratch(edge.from, edge.to) {
                    if forward && current != start {
                        continue;
                    }
                    if !forward {
                        // On the way, but its other writers are not.
                        if listed.insert(next) && !seen.contains(&next) {
                            out.push(next);
                        }
                        continue;
                    }
                }

                if seen.insert(next) {
                    if listed.insert(next) {
                        out.push(next);
                    }
                    queue.push(next);
                }
            }
        }

        out.sort_by_key(|id| id.0);
        out
    }

    /// Entities with no edges at all.
    pub fn orphans(&self) -> Vec<EntityId> {
        self.entities
            .iter()
            .filter(|e| self.fan_in(e.id) == 0 && self.fan_out(e.id) == 0)
            .map(|e| e.id)
            .collect()
    }

    /// Strongly connected components with more than one member, plus
    /// self-loops. Finding these must never require following the cycle.
    pub fn cycles(&self) -> Vec<Vec<EntityId>> {
        let mut found: Vec<Vec<EntityId>> = tarjan_scc(&self.graph)
            .into_iter()
            .filter(|component| component.len() > 1)
            .map(|component| {
                let mut ids: Vec<EntityId> = component
                    .iter()
                    .filter_map(|n| self.graph.node_weight(*n).copied())
                    .collect();
                ids.sort_by_key(|id| id.0);
                ids
            })
            .collect();

        for edge in &self.edges {
            if edge.from == edge.to && !found.iter().any(|c| c.contains(&edge.from)) {
                found.push(vec![edge.from]);
            }
        }

        found.sort_by_key(|component| component.first().map(|id| id.0).unwrap_or(0));
        found
    }

    /// Dependency order, or `None` where the graph has a cycle. Callers must
    /// handle `None` rather than assuming acyclicity — real studies contain
    /// circular includes.
    pub fn topological_order(&self) -> Option<Vec<EntityId>> {
        toposort(&self.graph, None).ok().map(|order| {
            order
                .iter()
                .filter_map(|n| self.graph.node_weight(*n).copied())
                .collect()
        })
    }

    /// Every program reachable from a driver, by `%include`, transitively.
    /// `None` when the study has no driver at all — "unreachable" is not a
    /// question Klew can answer without one, the same honesty DEAD004 already
    /// insists on rather than calling every program in the study unreached.
    ///
    /// One definition, so a caller cannot end up asking "reachable from
    /// what" two different ways. [`program_run_order`] is the first other
    /// user: an archived predecessor or a frozen submission copy is never
    /// reachable, which is exactly the property that matters to it.
    ///
    /// [`program_run_order`]: Self::program_run_order
    fn reachable_from_drivers(&self) -> Option<BTreeSet<EntityId>> {
        let drivers: Vec<EntityId> = self
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Program && is_driver(self, e.id))
            .map(|e| e.id)
            .collect();

        if drivers.is_empty() {
            return None;
        }

        let mut reachable: BTreeSet<EntityId> = drivers.iter().copied().collect();
        let mut queue = drivers;
        while let Some(current) = queue.pop() {
            for edge in &self.edges {
                if edge.kind != EdgeKind::Includes || edge.from != current {
                    continue;
                }
                if reachable.insert(edge.to) {
                    queue.push(edge.to);
                }
            }
        }
        Some(reachable)
    }

    /// The order to run the programs in, as waves.
    ///
    /// Program A must run before program B when A writes a dataset B reads.
    /// Programs within a wave have no such dependency on each other, so they
    /// can be run in any order or in parallel — which is the form the answer
    /// has to take to be usable on a real schedule.
    ///
    /// Cycles do not collapse the answer. `topological_order` returns `None`
    /// for the whole graph if anything at all is circular, and real studies
    /// are circular often enough that this would blank the view exactly when
    /// it is most needed. Programs caught in a cycle are listed in
    /// `undetermined` instead, and everything else keeps its order.
    pub fn program_run_order(&self) -> RunOrder {
        // Project onto programs: A -> B when A writes something B reads. A
        // program reading a dataset it wrote itself is excluded, or every
        // ordinary program would depend on itself and be undetermined.
        let mut writers: HashMap<EntityId, Vec<EntityId>> = HashMap::new();
        let mut readers: HashMap<EntityId, Vec<EntityId>> = HashMap::new();

        // A WORK name is only the same dataset to two programs that could
        // actually be in one session together. `pgm/adam/adex.sas` and an
        // archived `v1_adex_preamend1.sas` each building their own
        // `work.exsum` is a coincidence of two scratch tables that will
        // never coexist, not a hand-off — but Klew's entities are
        // deduplicated by name alone (`entities.rs`), so without this the
        // archived copy's write and the live program's read collapse into
        // one entity and manufacture a cycle between programs that never
        // run together. A permanent dataset has no such escape: SDTM.DM
        // really is the same dataset everywhere, reachable or not, so only
        // WORK gets the filter.
        let reachable = self.reachable_from_drivers();
        let is_live = |id: &EntityId| reachable.as_ref().is_none_or(|set| set.contains(id));

        // Both kinds are stored program -> dataset in `self.edges`; only the
        // petgraph projection flips `Writes` so cycles are representable.
        for edge in &self.edges {
            let target_is_work = self
                .entity(edge.to)
                .is_some_and(|e| e.kind == EntityKind::Dataset && e.name.starts_with("WORK."));
            if target_is_work && !is_live(&edge.from) {
                continue;
            }
            if edge.kind == EdgeKind::Reads && self.owns_scratch(edge.from, edge.to) {
                continue;
            }
            match edge.kind {
                EdgeKind::Writes => writers.entry(edge.to).or_default().push(edge.from),
                EdgeKind::Reads => readers.entry(edge.to).or_default().push(edge.from),
                _ => {}
            }
        }

        let programs: Vec<EntityId> = self
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Program)
            .map(|e| e.id)
            .collect();

        let mut needs: HashMap<EntityId, BTreeSet<EntityId>> =
            programs.iter().map(|id| (*id, BTreeSet::new())).collect();

        for (dataset, produced_by) in &writers {
            for consumer in readers.get(dataset).into_iter().flatten() {
                for producer in produced_by {
                    if producer == consumer {
                        continue;
                    }
                    if let Some(set) = needs.get_mut(consumer) {
                        set.insert(*producer);
                    }
                }
            }
        }

        // Kahn's algorithm by levels. Whatever still has unmet dependencies
        // when no further wave can be emitted is circular.
        let mut remaining: BTreeSet<EntityId> = programs.iter().copied().collect();
        let mut waves: Vec<Vec<EntityId>> = Vec::new();

        loop {
            let ready: Vec<EntityId> = remaining
                .iter()
                .filter(|id| {
                    needs
                        .get(id)
                        .map(|deps| !deps.iter().any(|d| remaining.contains(d)))
                        .unwrap_or(true)
                })
                .copied()
                .collect();

            if ready.is_empty() {
                break;
            }
            for id in &ready {
                remaining.remove(id);
            }
            waves.push(ready);
        }

        RunOrder {
            waves,
            undetermined: remaining.into_iter().collect(),
        }
    }

    /// Share of dataset references that are `Literal` or `ResolvedMacroVar`.
    /// `None` when there are none to measure, which is not the same as 0%.
    pub fn resolution_coverage(&self) -> Option<f32> {
        let refs: Vec<&Edge> = self
            .edges
            .iter()
            .filter(|e| matches!(e.kind, EdgeKind::Reads | EdgeKind::Writes))
            // Datasets only, as the name says. When deliverables became
            // entities they arrived on `Writes` edges and silently entered this
            // metric, dropping the messy fixture from 95.4% to 93.3% — so a
            // study scored *worse* for having its outputs identified, and the
            // headline honesty number stopped meaning what it is documented to
            // mean. An output's name is reported by TRACE001 either way.
            .filter(|e| {
                self.entity(e.to)
                    .is_some_and(|entity| entity.kind == EntityKind::Dataset)
            })
            .collect();
        if refs.is_empty() {
            return None;
        }
        let verifiable = refs
            .iter()
            .filter(|e| {
                matches!(
                    e.resolution,
                    Resolution::Literal | Resolution::ResolvedMacroVar { .. }
                )
            })
            .count();
        Some(verifiable as f32 / refs.len() as f32)
    }
}
