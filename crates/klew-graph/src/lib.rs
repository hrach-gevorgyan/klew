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

pub use build::{build, describe_context, ProgramInput};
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

#[derive(Debug)]
pub struct ProjectGraph {
    entities: Vec<Entity>,
    edges: Vec<Edge>,
    diagnostics: Vec<ParseDiagnostic>,
    graph: DiGraph<EntityId, EdgeKind>,
    nodes: HashMap<EntityId, NodeIndex>,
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

    /// Walks read and write edges only. Visited nodes are never re-entered, so
    /// a study whose programs feed each other in a loop terminates rather than
    /// hanging the tool.
    fn trace(&self, start: EntityId, forward: bool) -> Vec<EntityId> {
        let mut seen: HashSet<EntityId> = HashSet::from([start]);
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

                if let Some(next) = next {
                    if seen.insert(next) {
                        out.push(next);
                        queue.push(next);
                    }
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

    /// Share of dataset references that are `Literal` or `ResolvedMacroVar`.
    /// `None` when there are none to measure, which is not the same as 0%.
    pub fn resolution_coverage(&self) -> Option<f32> {
        let refs: Vec<&Edge> = self
            .edges
            .iter()
            .filter(|e| matches!(e.kind, EdgeKind::Reads | EdgeKind::Writes))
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
