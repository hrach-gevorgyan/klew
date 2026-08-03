//! Renders a project graph as a Mermaid diagram.
//!
//! Deliberately throwaway (`ROADMAP.md`): the real viewer is Phase 7. This
//! exists so there is something to look at after four phases that produced
//! nothing visible, and because a picture of a real study's lineage is the
//! fastest way to notice the graph is wrong.
//!
//! The one thing it takes seriously is honesty: a reference Klew could not
//! verify is drawn differently from one it could, so the diagram never implies
//! more certainty than the analysis has.

use klew_graph::ProjectGraph;
use klew_model::{EdgeKind, Entity, EntityId, EntityKind, Resolution};

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Include macros, libraries, includes and macro variables. Off by default
    /// because a lineage picture is what people want to see first.
    pub all_kinds: bool,
    /// Mermaid becomes unreadable, and slow, well before this.
    pub max_nodes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            all_kinds: false,
            max_nodes: 300,
        }
    }
}

pub struct Rendered {
    pub diagram: String,
    /// Nodes left out by `max_nodes`. Never silent: the caller prints this.
    pub omitted: usize,
}

pub fn render(graph: &ProjectGraph, options: Options) -> Rendered {
    let included: Vec<&Entity> = graph
        .entities()
        .iter()
        .filter(|entity| options.all_kinds || is_lineage_kind(entity.kind))
        .collect();

    // Keep the busiest entities when truncating — a study's hot spots are what
    // a first look is for.
    let mut ranked: Vec<&Entity> = included.clone();
    ranked.sort_by_key(|entity| {
        std::cmp::Reverse(graph.fan_in(entity.id) + graph.fan_out(entity.id))
    });
    let omitted = ranked.len().saturating_sub(options.max_nodes);
    ranked.truncate(options.max_nodes);

    let mut kept: Vec<&Entity> = ranked;
    kept.sort_by_key(|entity| entity.id.0);
    let keep = |id: EntityId| kept.iter().any(|entity| entity.id == id);

    let mut out = String::from("graph LR\n");
    out.push_str(
        "  classDef program fill:#ffffff,stroke:#5f6368,stroke-width:1px;\n\
         \x20 classDef dataset fill:#e8f0fe,stroke:#1a73e8,stroke-width:1px;\n\
         \x20 classDef external fill:#f1f3f4,stroke:#80868b,stroke-dasharray:3 3;\n\
         \x20 classDef unverified fill:#fce8e6,stroke:#d93025,stroke-dasharray:4 4;\n\
         \x20 classDef output fill:#fef7e0,stroke:#b8791f,stroke-width:2px;\n\
         \x20 classDef other fill:#f8f9fa,stroke:#9aa0a6;\n\n",
    );

    for entity in &kept {
        let id = node_id(entity.id);
        let label = escape(&display_name(entity));
        let shape = match entity.kind {
            EntityKind::Dataset => format!("{id}[({label})]"),
            EntityKind::Program => format!("{id}[{label}]"),
            // A deliverable gets the document shape, so the things the study
            // exists to produce are distinguishable at a glance.
            EntityKind::Output => format!("{id}[/{label}/]"),
            _ => format!("{id}{{{{{label}}}}}"),
        };
        out.push_str(&format!("  {shape}:::{}\n", class_of(entity)));
    }

    out.push('\n');

    for edge in graph.edges() {
        if !keep(edge.from) || !keep(edge.to) {
            continue;
        }
        if !options.all_kinds && !matches!(edge.kind, EdgeKind::Reads | EdgeKind::Writes) {
            continue;
        }

        let arrow = if verified(&edge.resolution) {
            "-->"
        } else {
            // Dotted: Klew cannot confirm this edge points where it says.
            "-.->"
        };
        out.push_str(&format!(
            "  {} {arrow}|{}| {}\n",
            node_id(edge.from),
            edge_label(edge.kind),
            node_id(edge.to)
        ));
    }

    Rendered {
        diagram: out,
        omitted,
    }
}

fn is_lineage_kind(kind: EntityKind) -> bool {
    // Deliverables belong in the default view: a lineage diagram that stops at
    // the last scratch dataset leaves out the thing the study is for (D017).
    matches!(
        kind,
        EntityKind::Program | EntityKind::Dataset | EntityKind::Output
    )
}

fn class_of(entity: &Entity) -> &'static str {
    if !verified(&entity.resolution) {
        return "unverified";
    }
    if entity.is_external {
        return "external";
    }
    match entity.kind {
        EntityKind::Program => "program",
        EntityKind::Dataset => "dataset",
        EntityKind::Output => "output",
        _ => "other",
    }
}

fn verified(resolution: &Resolution) -> bool {
    matches!(
        resolution,
        Resolution::Literal | Resolution::ResolvedMacroVar { .. }
    )
}

/// Programs are shown by file name; the full path is unreadable in a box.
/// Unverifiable datasets are shown as written, not as the normalized guess.
fn display_name(entity: &Entity) -> String {
    match entity.kind {
        EntityKind::Program => entity
            .name
            .rsplit('/')
            .next()
            .unwrap_or(&entity.name)
            .to_string(),
        EntityKind::Dataset if !verified(&entity.resolution) => entity.raw_name.clone(),
        _ => entity.name.clone(),
    }
}

fn edge_label(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::Reads => "reads",
        EdgeKind::Writes => "writes",
        EdgeKind::Calls => "calls",
        EdgeKind::Includes => "includes",
        EdgeKind::Defines => "defines",
        EdgeKind::UsesMacroVar => "uses",
        EdgeKind::AssignsLibref => "libname",
        _ => "",
    }
}

fn node_id(id: EntityId) -> String {
    format!("E{}", id.0)
}

/// Mermaid has no escape syntax inside labels; the characters that break it
/// are replaced rather than escaped.
fn escape(text: &str) -> String {
    text.replace('"', "'")
        .replace(['[', ']', '{', '}', '(', ')'], "")
        .replace('|', "/")
        .replace('\n', " ")
}
