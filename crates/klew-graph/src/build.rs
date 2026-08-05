//! Facts to graph.

use klew_model::{
    Edge, EdgeKind, EntityKind, FileId, ParseDiagnostic, Resolution, StepContext, StepKind,
};
use klew_sas::{Fact, ParsedFile};

use klew_sas::{include_matches, normalize_path};

use crate::{entities::EntityRegistry, ProjectGraph};

/// One program and where it came from. The path is relative to the project
/// root, which is what makes include resolution and reporting possible.
#[derive(Debug, Clone, Copy)]
pub struct ProgramInput<'a> {
    pub file: FileId,
    pub path: &'a str,
    pub parsed: &'a ParsedFile,
}

/// Builds the project graph. Deterministic: the same inputs in the same order
/// always produce byte-identical output, which is what lets `audit.json` be
/// diffed between runs.
pub fn build(programs: &[ProgramInput]) -> ProjectGraph {
    let mut registry = EntityRegistry::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut diagnostics: Vec<ParseDiagnostic> = Vec::new();

    // Every program becomes an entity first, so an %include or a macro call
    // can resolve against a file that appears later in the list.
    let program_ids: Vec<_> = programs
        .iter()
        .map(|program| {
            registry.intern(
                EntityKind::Program,
                &normalize_path(program.path),
                program.path,
                Resolution::Literal,
            )
        })
        .collect();

    // Macro definitions next, for the same reason: a call may precede its
    // definition, in another file or in this one.
    for (program, program_id) in programs.iter().zip(&program_ids) {
        for fact in &program.parsed.facts {
            if let Fact::DefinesMacro { name, params, at } = fact {
                let macro_id = registry.intern(EntityKind::Macro, name, name, Resolution::Literal);
                registry.set_defined_at(macro_id, *at);
                registry.set_params(
                    macro_id,
                    params
                        .iter()
                        .map(|p| {
                            //  reads as a keyword parameter at a glance;
                            //  as a positional one. That distinction is
                            // the whole difference at a call site.
                            if p.default.is_some() {
                                format!("{}=", p.name.to_lowercase())
                            } else {
                                p.name.to_lowercase()
                            }
                        })
                        .collect(),
                );
                edges.push(Edge {
                    from: *program_id,
                    to: macro_id,
                    kind: EdgeKind::Defines,
                    at: *at,
                    resolution: Resolution::Literal,
                    context: None,
                });
            }
        }
    }

    for (program, program_id) in programs.iter().zip(&program_ids) {
        diagnostics.extend(program.parsed.diagnostics.iter().cloned());

        for fact in &program.parsed.facts {
            match fact {
                Fact::DefinesMacro { .. } => {} // already handled

                Fact::Reads {
                    dataset,
                    at,
                    context,
                }
                | Fact::Writes {
                    dataset,
                    at,
                    context,
                } => {
                    // An unresolvable reference is keyed by where it appears,
                    // not just by its text. Two macros that both write
                    // `&outds` are not writing the same dataset, and merging
                    // them would draw an edge between unrelated programs —
                    // a fabricated claim, which is worse than a missing one.
                    // Reports show `raw_name`; this is only the identity.
                    // Fabricating the identity is what makes it synthetic, so
                    // the flag is set here rather than inferred from the
                    // resolution later — the two could drift apart.
                    let fabricated = matches!(dataset.resolution, Resolution::Unresolvable { .. });
                    let name = if fabricated {
                        format!(
                            "{}@{}:{}",
                            dataset.name,
                            normalize_path(program.path),
                            at.line_start
                        )
                    } else {
                        dataset.name.clone()
                    };

                    let dataset_id = registry.intern_as(
                        EntityKind::Dataset,
                        &name,
                        &dataset.raw,
                        dataset.resolution.clone(),
                        fabricated,
                    );
                    let kind = if matches!(fact, Fact::Reads { .. }) {
                        EdgeKind::Reads
                    } else {
                        EdgeKind::Writes
                    };
                    edges.push(Edge {
                        from: *program_id,
                        to: dataset_id,
                        kind,
                        at: *at,
                        resolution: dataset.resolution.clone(),
                        context: Some(context.clone()),
                    });
                }

                Fact::CallsMacro { name, at } => {
                    let macro_id =
                        registry.intern(EntityKind::Macro, name, name, Resolution::Literal);
                    // Defined nowhere in the project: an autocall member, a
                    // compiled catalog, or a genuine typo. Marked external and
                    // not followed — TRACE003 decides which it is.
                    if registry
                        .get(macro_id)
                        .is_some_and(|e| e.defined_at.is_none())
                    {
                        registry.mark_external(macro_id);
                    }
                    edges.push(Edge {
                        from: *program_id,
                        to: macro_id,
                        kind: EdgeKind::Calls,
                        at: *at,
                        resolution: Resolution::Literal,
                        context: None,
                    });
                }

                Fact::Includes {
                    target,
                    raw,
                    at,
                    resolution,
                } => {
                    let included = programs
                        .iter()
                        .position(|candidate| include_matches(candidate.path, target));

                    let to = match included {
                        Some(index) => program_ids[index],
                        None => {
                            // Outside the project boundary: recorded, marked,
                            // and not followed.
                            let id = registry.intern(
                                EntityKind::ExternalFile,
                                &normalize_path(target),
                                raw,
                                resolution.clone(),
                            );
                            registry.mark_external(id);
                            id
                        }
                    };

                    edges.push(Edge {
                        from: *program_id,
                        to,
                        kind: EdgeKind::Includes,
                        at: *at,
                        resolution: resolution.clone(),
                        context: None,
                    });
                }

                Fact::AssignsLibref {
                    libref,
                    path,
                    at,
                    resolution,
                } => {
                    let library_id = registry.intern(
                        EntityKind::Library,
                        &libref.to_ascii_uppercase(),
                        path,
                        resolution.clone(),
                    );
                    edges.push(Edge {
                        from: *program_id,
                        to: library_id,
                        kind: EdgeKind::AssignsLibref,
                        at: *at,
                        resolution: resolution.clone(),
                        context: None,
                    });
                }

                Fact::AssignsMacroVar {
                    name,
                    at,
                    resolution,
                }
                | Fact::UsesMacroVar {
                    name,
                    at,
                    resolution,
                } => {
                    let var_id = registry.intern(
                        EntityKind::MacroVariable,
                        &name.to_ascii_uppercase(),
                        name,
                        resolution.clone(),
                    );
                    if matches!(fact, Fact::AssignsMacroVar { .. }) {
                        registry.set_defined_at(var_id, *at);
                    }
                    edges.push(Edge {
                        from: *program_id,
                        to: var_id,
                        kind: EdgeKind::UsesMacroVar,
                        at: *at,
                        resolution: resolution.clone(),
                        context: None,
                    });
                }

                Fact::DefinesFormat {
                    name,
                    value_count,
                    at,
                    // The graph carries the format as an entity; whether two
                    // definitions of it agree is FMT001's question, not the
                    // lineage graph's.
                    content: _,
                } => {
                    let format_id =
                        registry.intern(EntityKind::Format, name, name, Resolution::Literal);
                    registry.set_defined_at(format_id, *at);
                    registry.set_value_count(format_id, *value_count);
                    edges.push(Edge {
                        from: *program_id,
                        to: format_id,
                        kind: EdgeKind::Defines,
                        at: *at,
                        resolution: Resolution::Literal,
                        context: None,
                    });
                }

                Fact::UsesFormat { name, at } => {
                    let format_id =
                        registry.intern(EntityKind::Format, name, name, Resolution::Literal);
                    edges.push(Edge {
                        from: *program_id,
                        to: format_id,
                        kind: EdgeKind::UsesFormat,
                        at: *at,
                        resolution: Resolution::Literal,
                        context: None,
                    });
                }

                // A deliverable. Modelled as a `Writes` edge to an `Output`
                // entity so every existing lineage traversal reaches it
                // without a special case — walking forward from a dataset now
                // ends at the table it feeds rather than at a scratch dataset.
                Fact::ProducesOutput {
                    name,
                    raw,
                    at,
                    resolution,
                    ..
                } => {
                    let output_id =
                        registry.intern(EntityKind::Output, name, raw, resolution.clone());
                    edges.push(Edge {
                        from: *program_id,
                        to: output_id,
                        kind: EdgeKind::Writes,
                        at: *at,
                        resolution: resolution.clone(),
                        context: None,
                    });
                }

                // `Fact` is non-exhaustive. A variant added later and not
                // handled here would vanish from the graph without a trace,
                // which is the one failure mode this project cannot have.
                other => diagnostics.push(ParseDiagnostic {
                    file: program.file,
                    span: Some(other.span()),
                    kind: klew_model::DiagnosticKind::UnknownConstruct,
                    message: "fact kind not handled by the graph builder; \
                              it contributes no edge"
                        .to_string(),
                }),
            }
        }
    }

    // A format applied but never defined here comes from a site catalog or an
    // autoexec. Decided after every fact is in, not when the use is seen: the
    // definition may live in a file that is walked later, and marking on first
    // use would call a locally-defined format external half the time.
    let external_formats: Vec<klew_model::EntityId> = registry
        .entities()
        .iter()
        .filter(|e| e.kind == EntityKind::Format && e.defined_at.is_none())
        .map(|e| e.id)
        .collect();
    for id in external_formats {
        registry.mark_external(id);
    }

    ProjectGraph::assemble(registry.into_entities(), edges, diagnostics)
}

/// The step a fact came from, for reports that say "read at line 42, inside
/// the PROC SORT at line 40".
pub fn describe_context(context: &StepContext) -> String {
    match &context.step_kind {
        StepKind::DataStep => format!("data step at line {}", context.step_span.line_start),
        StepKind::Proc(name) => format!("PROC {name} at line {}", context.step_span.line_start),
        StepKind::MacroBody => format!("macro body at line {}", context.step_span.line_start),
        _ => format!("step at line {}", context.step_span.line_start),
    }
}
