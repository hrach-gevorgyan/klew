//! Classifying what each program is *for*.
//!
//! Deterministic and evidence-based. Where the evidence does not decide, the
//! answer is `Unclassified` — a confident wrong label is worse than an honest
//! blank, because the execution order is built on these and a macro library
//! filed as Production puts it in a wave.

use std::collections::{BTreeMap, BTreeSet};

use klew_model::{EdgeKind, EntityId, EntityKind, ProgramRole};

use crate::ProjectGraph;

/// A driver includes at least this many other programs.
///
/// Two, not the three the rebuild spec suggested. A study with exactly two
/// analysis programs still has a driver, and the discriminator that does the
/// real work is "produces no data of its own" — see [`is_driver`].
pub const MIN_INCLUDES_FOR_DRIVER: usize = 2;

/// How this study marks QC, and any roles the team has set by hand.
///
/// Conventions differ between organisations and Klew does not get to have an
/// opinion about which is right. Nothing here has a default that guesses: the
/// QC library list is empty unless configured, and `PROC COMPARE` — which
/// means the same thing everywhere — carries the detection on its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoleConfig {
    /// Librefs a QC program writes to, uppercased.
    pub qc_libraries: Vec<String>,
    /// Path fragments marking a QC program: `qc_`, `/validation/`.
    pub qc_patterns: Vec<String>,
    /// Roles set by hand, keyed by the program's normalized name.
    pub overrides: BTreeMap<String, ProgramRole>,
}

/// True when this program orchestrates rather than analyses.
///
/// One definition, used by both the role classifier and RISK006. Two that
/// disagreed would be a defect waiting to happen (D018).
pub fn is_driver(graph: &ProjectGraph, program: EntityId) -> bool {
    let includes = graph
        .edges()
        .iter()
        .filter(|e| e.kind == EdgeKind::Includes && e.from == program)
        .filter(|e| {
            graph
                .entity(e.to)
                .is_some_and(|t| t.kind == EntityKind::Program)
        })
        .map(|e| e.to)
        .collect::<BTreeSet<_>>();

    includes.len() >= MIN_INCLUDES_FOR_DRIVER && writes_of(graph, program).is_empty()
}

fn writes_of(graph: &ProjectGraph, program: EntityId) -> BTreeSet<EntityId> {
    graph
        .edges()
        .iter()
        .filter(|e| e.kind == EdgeKind::Writes && e.from == program)
        .filter(|e| {
            graph
                .entity(e.to)
                .is_some_and(|t| t.kind == EntityKind::Dataset)
        })
        .map(|e| e.to)
        .collect()
}

/// Facts the graph cannot see, supplied by the caller from the parse.
///
/// A macro library is the case that forces this. Its macros contain
/// `data &out; set &data; run;`, so from the graph it looks exactly like a
/// program that writes datasets — and five of `abc001_study`'s six macro files
/// were classified `Production` before this existed. Whether a step sits
/// inside a `%macro` or at file level is block structure, which lives in
/// klew-sas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramFacts {
    /// Programs running `PROC COMPARE`.
    pub runs_proc_compare: BTreeSet<EntityId>,
    /// Programs whose steps all sit inside `%macro` definitions.
    pub macro_only: BTreeSet<EntityId>,
    /// Programs defining formats.
    pub defines_formats: BTreeSet<EntityId>,
}

fn produces_deliverable(graph: &ProjectGraph, program: EntityId) -> bool {
    graph.edges().iter().any(|e| {
        e.kind == EdgeKind::Writes
            && e.from == program
            && graph
                .entity(e.to)
                .is_some_and(|t| t.kind == EntityKind::Output)
    })
}

fn defines_macro(graph: &ProjectGraph, program: EntityId) -> bool {
    // Filtered on the *target* kind: `Defines` also carries PROC FORMAT, and
    // without this a format catalog is classified as a macro library.
    graph.edges().iter().any(|e| {
        e.kind == EdgeKind::Defines
            && e.from == program
            && graph
                .entity(e.to)
                .is_some_and(|t| t.kind == EntityKind::Macro)
    })
}

fn assigns_libref(graph: &ProjectGraph, program: EntityId) -> bool {
    graph
        .edges()
        .iter()
        .any(|e| e.kind == EdgeKind::AssignsLibref && e.from == program)
}

/// Classifies every program in the graph.
///
/// Order matters and is deliberate. A QC program writes datasets nothing reads
/// and would otherwise look terminal; a driver includes programs and would
/// otherwise look like setup. Each test is tried against the strongest
/// evidence first.
pub fn classify(
    graph: &ProjectGraph,
    config: &RoleConfig,
    facts: &ProgramFacts,
) -> BTreeMap<EntityId, ProgramRole> {
    let programs: Vec<EntityId> = graph
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Program && !e.is_external)
        .map(|e| e.id)
        .collect();

    // Everything a driver reaches, so an unreached program can be told apart
    // from one that is simply last in the chain.
    let drivers: Vec<EntityId> = programs
        .iter()
        .copied()
        .filter(|p| is_driver(graph, *p))
        .collect();

    let mut reachable: BTreeSet<EntityId> = drivers.iter().copied().collect();
    let mut queue: Vec<EntityId> = drivers.clone();
    while let Some(current) = queue.pop() {
        for edge in graph.edges() {
            if edge.kind == EdgeKind::Includes && edge.from == current && reachable.insert(edge.to)
            {
                queue.push(edge.to);
            }
        }
    }

    // Which programs read each dataset, so "writes something *another*
    // program uses" can be asked. A program that writes a work dataset and
    // reads it back is self-contained and feeds nothing — counting that as
    // production filed an ad-hoc review script as part of the study.
    let mut readers: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
    for edge in graph.edges() {
        if edge.kind == EdgeKind::Reads {
            readers.entry(edge.to).or_default().insert(edge.from);
        }
    }

    let mut roles = BTreeMap::new();

    for program in programs {
        let Some(entity) = graph.entity(program) else {
            continue;
        };

        // A team's own answer always wins.
        if let Some(role) = config.overrides.get(&entity.name) {
            roles.insert(program, *role);
            continue;
        }

        let writes = writes_of(graph, program);
        let name = entity.name.to_ascii_uppercase();

        // QC first: these write datasets nothing reads and would otherwise be
        // mistaken for terminal analysis programs.
        let qc_by_library = writes.iter().any(|d| {
            graph.entity(*d).is_some_and(|ds| {
                ds.name
                    .split_once('.')
                    .is_some_and(|(lib, _)| config.qc_libraries.iter().any(|q| q == lib))
            })
        });
        let qc_by_name = config
            .qc_patterns
            .iter()
            .any(|p| name.contains(&p.to_ascii_uppercase()));

        // Feeds something else — self-reads excluded.
        let feeds_another = writes.iter().any(|dataset| {
            readers
                .get(dataset)
                .is_some_and(|who| who.iter().any(|r| *r != program))
        });

        let role = if is_driver(graph, program) {
            ProgramRole::Driver
        } else if qc_by_library || qc_by_name || facts.runs_proc_compare.contains(&program) {
            ProgramRole::QC
        } else if facts.macro_only.contains(&program) && defines_macro(graph, program) {
            // Checked before Production: every write in this file happens
            // inside a macro body, so the file itself produces nothing.
            ProgramRole::MacroLibrary
        } else if produces_deliverable(graph, program) {
            ProgramRole::Output
        } else if writes.is_empty()
            && (assigns_libref(graph, program) || facts.defines_formats.contains(&program))
        {
            ProgramRole::Setup
        } else if feeds_another {
            ProgramRole::Production
        } else if !reachable.contains(&program) && !drivers.is_empty() {
            // Nothing runs it and nothing uses what it makes.
            ProgramRole::Adhoc
        } else if !writes.is_empty() {
            // Produces data nothing here reads, but it is part of the run — a
            // terminal analysis dataset is the usual case.
            ProgramRole::Production
        } else {
            ProgramRole::Unclassified
        };

        roles.insert(program, role);
    }

    roles
}
