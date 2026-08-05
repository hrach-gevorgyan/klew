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

/// Why a `PROC COMPARE` cannot show the two implementations agree.
///
/// **One definition, and every consumer reads it.** The report used to carry
/// two: the QC card counted `id` and `keep=`/`drop=` as narrowing, QC020 did
/// not, and the same five comparisons were reported as five on one screen and
/// one on another. Neither number was wrong for its own rule, which is what
/// made it impossible for a reader to notice.
///
/// Ordered strictest first, and each named by the word a programmer would use:
///
/// * `criterion` — a difference below it counts as equal
/// * `method` — changes how "equal" is measured at all
/// * `id` — pairs rows by key, so a different order, or a row missing from one
///   side, can pass
/// * `keep/drop` — variables removed from the comparison entirely
/// * `var` — only the named variables are compared, and the rest were never
///   looked at. The widest hole of the five: `var AVAL BASE CHG;` on a
///   thirty-variable dataset passes on three.
/// * `no listall` — the log names no values, so a failure leaves no record of
///   what differed
///
/// The last one narrows nothing, and belongs because the question is whether
/// the check could have caught a difference *and* whether anybody could tell
/// afterwards. A comparison that fails silently fails that as surely as one
/// that was allowed to pass.
pub fn unfair_because(compare: &crate::rules::statements::Compare) -> Vec<String> {
    let mut reasons = Vec::new();
    if compare.criterion.is_some() {
        reasons.push("criterion".to_string());
    }
    if compare.method.is_some() {
        reasons.push("method".to_string());
    }
    if !compare.id_variables.is_empty() {
        reasons.push("id".to_string());
    }
    if !compare.narrowed.is_empty() {
        reasons.push("keep/drop".to_string());
    }
    if !compare.var_variables.is_empty() {
        reasons.push("var".to_string());
    }
    if !compare.has_listall && !compare.has_allobs {
        reasons.push("no listall".to_string());
    }
    reasons
}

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
                unfair_because: unfair_because(&compare),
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

    // The same key and the same default the rule uses, which is what the
    // catalogue documents as the method. This read `QC010.shingle`,
    // defaulting to 8, so one copied QC program came out as 61% in the
    // finding and 58% on the card — and a study tuning either key moved one
    // number and not the other.
    let shingle = context.thresholds.count("QC010.shingle_tokens", 5) as usize;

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
