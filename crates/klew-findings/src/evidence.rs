//! Facts the report needs that no single rule owns.
//!
//! A rule reports what is wrong. These describe what is *there*, whether or
//! not anything is wrong with it -- the options every PROC COMPARE ran with,
//! and how much each QC program resembles what it checks. Both are read from
//! the same statements the rules judge, and both are exported for every
//! occurrence rather than only the ones that crossed a threshold: a table
//! showing 74% beside one program and nothing beside the others reads as
//! though the others were never measured.

use std::collections::BTreeSet;

use crate::context::AnalysisContext;

/// The `PROC COMPARE` steps this study runs, and how strict each one is.
///
/// Read out of the same statements QC020 judges, and exported whether or not a
/// rule fired: the QC coverage table needs to show the options for *every*
/// comparison, because "checked" and "checked exactly" are different claims
/// and only one of them is worth much.
pub fn comparisons(context: &AnalysisContext) -> Vec<klew_model::Comparison> {
    let mut out = Vec::new();

    for program in &context.programs {
        for compare in crate::rules::statements::compares_in(program) {
            let mut options: Vec<String> = Vec::new();
            if let Some(criterion) = &compare.criterion {
                options.push(format!("criterion={criterion}"));
            }
            if let Some(method) = &compare.method {
                options.push(format!("method={}", method.to_lowercase()));
            }
            if compare.has_listall {
                options.push("listall".to_string());
            }
            if compare.has_allobs {
                options.push("allobs".to_string());
            }

            // Exact means nothing in the options loosens the match. `listall`
            // and `allobs` change what is *printed*, never what counts as
            // equal, so they do not make a comparison inexact.
            let exact = compare.criterion.is_none() && compare.method.is_none();

            out.push(klew_model::Comparison {
                program: program.entity,
                base: compare.base.clone(),
                compare: compare.compare.clone(),
                options,
                exact,
                id_variables: compare.id_variables.clone(),
                narrowed: compare.narrowed.clone(),
                at: compare.at,
            });
        }
    }

    out.sort_by_key(|c| (c.program, c.at.line_start));
    out
}

/// How much each QC program resembles the program it checks.
///
/// Exported for every pair, not only the ones over QC010's threshold. A
/// coverage table that shows 74% beside one program and nothing beside the
/// others reads as though the others were not measured; showing 9% and 12% is
/// what makes the 74% mean something.
pub fn independence(context: &AnalysisContext) -> Vec<klew_model::Independence> {
    use klew_model::EdgeKind;

    let shingle = context.thresholds.count("QC010.shingle", 8) as usize;

    // Which program writes each dataset. A QC program reads what production
    // wrote, and that is how the pair is found.
    let mut written_by: std::collections::BTreeMap<klew_model::EntityId, klew_model::EntityId> =
        std::collections::BTreeMap::new();
    for edge in context.graph.edges() {
        if edge.kind == EdgeKind::Writes {
            written_by.entry(edge.to).or_insert(edge.from);
        }
    }

    let mut out = Vec::new();
    for qc in &context.programs {
        if !crate::rules::run_evidence::runs_proc_compare(qc) {
            continue;
        }

        let mut counterparts: BTreeSet<klew_model::EntityId> = BTreeSet::new();
        for edge in context.graph.edges() {
            if edge.kind != EdgeKind::Reads || edge.from != qc.entity {
                continue;
            }
            if let Some(dev) = written_by.get(&edge.to) {
                if *dev != qc.entity {
                    counterparts.insert(*dev);
                }
            }
        }

        for dev_id in counterparts {
            let Some(dev) = context.programs.iter().find(|p| p.entity == dev_id) else {
                continue;
            };
            let Some(ratio) = klew_metrics::similarity(qc.lexed, dev.lexed, shingle) else {
                continue;
            };
            out.push(klew_model::Independence {
                qc_program: qc.entity,
                production_program: dev_id,
                similarity: ratio,
            });
        }
    }

    out.sort_by(|a, b| {
        b.similarity
            .partial_cmp(&a.similarity)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}
