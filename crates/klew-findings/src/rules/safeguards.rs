//! Rules about operations that destroy or confuse data rather than merely
//! being untidy.
//!
//! Everything here shares a shape: the code compiles, the log is clean, and
//! the result is wrong or unrecoverable. That is why these outrank style.

use std::collections::{BTreeMap, BTreeSet};

use klew_model::{EdgeKind, EntityId, Evidence, FindingCategory, RuleId, Severity};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// SAFE001 — a step that reads a permanent dataset and writes the same one.
///
/// `data sdtm.ae; set sdtm.ae;` destroys its own input. There is no prior
/// version to compare against and no way back short of re-running everything
/// upstream, which in a locked study can mean a data transfer.
pub struct SourceOverwritten;

impl Rule for SourceOverwritten {
    fn id(&self) -> RuleId {
        RuleId::new("SAFE001")
    }
    fn name(&self) -> &'static str {
        "Datasets rebuilt from themselves"
    }
    fn looks_for(&self) -> &'static str {
        "Steps that read a saved dataset and write the same name, so the version that went in no longer exists"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "steps that overwrite their own input"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Critical
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            // Grouped by step. A program that reads SDTM.AE in one step and
            // rebuilds it in a later one from something else is doing
            // ordinary work; the defect is one step doing both.
            let mut reads: BTreeMap<String, Vec<&klew_sas::Fact>> = BTreeMap::new();
            let mut writes: BTreeMap<String, Vec<&klew_sas::Fact>> = BTreeMap::new();

            for fact in &program.parsed.facts {
                match fact {
                    klew_sas::Fact::Reads {
                        dataset,
                        context: c,
                        ..
                    } => {
                        if is_permanent(&dataset.name) && dataset.is_verifiable() {
                            reads
                                .entry(step_key(c, &dataset.name))
                                .or_default()
                                .push(fact);
                        }
                    }
                    klew_sas::Fact::Writes {
                        dataset,
                        context: c,
                        ..
                    } if is_permanent(&dataset.name) && dataset.is_verifiable() => {
                        writes
                            .entry(step_key(c, &dataset.name))
                            .or_default()
                            .push(fact);
                    }
                    _ => {}
                }
            }

            for (key, written) in &writes {
                if !reads.contains_key(key) {
                    continue;
                }
                let Some(name) = key.split_once('#').map(|(_, n)| n.to_string()) else {
                    continue;
                };
                if context.is_ignored("SAFE001", &name) {
                    continue;
                }
                let Some(at) = written.first().map(|f| f.span()) else {
                    continue;
                };

                drafts.push(
                    DraftBuilder::at(
                        at,
                        Evidence::SourceOverwritten {
                            dataset: name.clone(),
                        },
                    )
                    .title(format!("{name} is rebuilt from itself"))
                    .labelled(name.clone())
                    .detail(
                        "The step reads this dataset and writes the same name, so the version \
                         that went in no longer exists. Nothing can be compared against it, and \
                         getting it back means re-running whatever produced it.",
                    )
                    .remedy(
                        "Write to a new name and keep the original. If the intent really is to \
                         replace it, do that in a separate step so the input survives long \
                         enough to check the output against it.",
                    )
                    .build(),
                );
            }
        }

        drafts
    }
}

/// SAFE002 — one permanent dataset, more than one program writing it.
pub struct MultipleWriters;

impl Rule for MultipleWriters {
    fn id(&self) -> RuleId {
        RuleId::new("SAFE002")
    }
    fn name(&self) -> &'static str {
        "Datasets written by more than one program"
    }
    fn looks_for(&self) -> &'static str {
        "Saved datasets built in two places, where which version survives depends on which program ran last"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "datasets written by more than one program"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::Critical
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut writers: BTreeMap<EntityId, BTreeSet<EntityId>> = BTreeMap::new();
        for edge in context.graph.edges() {
            if edge.kind == EdgeKind::Writes {
                writers.entry(edge.to).or_default().insert(edge.from);
            }
        }

        writers
            .into_iter()
            .filter(|(_, who)| who.len() > 1)
            .filter_map(|(dataset, who)| {
                let entity = context.graph.entity(dataset)?;
                if entity.is_synthetic || !is_permanent(&entity.name) {
                    return None;
                }
                if context.is_ignored("SAFE002", &entity.name) {
                    return None;
                }

                let names: Vec<String> = who
                    .iter()
                    .filter_map(|id| context.graph.entity(*id))
                    .map(|e| e.raw_name.clone())
                    .collect();

                let at = context
                    .graph
                    .edges()
                    .iter()
                    .find(|e| e.kind == EdgeKind::Writes && e.to == dataset)
                    .map(|e| e.at)?;

                Some(
                    DraftBuilder::at(
                        at,
                        Evidence::MultipleWriters {
                            dataset: entity.name.clone(),
                            writers: who.iter().copied().collect(),
                        },
                    )
                    .title(format!(
                        "{} is written by {} programs",
                        entity.name,
                        who.len()
                    ))
                    .labelled(format!("{} — {}", entity.name, names.join(", ")))
                    .detail(
                        "Which version survives depends on which program ran last, and nothing \
                         in either file says so. A rerun in a different order silently changes \
                         what ships.",
                    )
                    .remedy(
                        "One dataset, one program that owns it. If both are needed, have the \
                         second write its own name and let something downstream combine them.",
                    )
                    .about(dataset)
                    .build(),
                )
            })
            .collect()
    }
}

/// `MERGE` with no `BY`, which joins on record position rather than on a key.
pub struct MergeWithoutBy;

impl Rule for MergeWithoutBy {
    fn id(&self) -> RuleId {
        RuleId::new("SAFE010")
    }
    fn name(&self) -> &'static str {
        "Files joined without saying what to match on"
    }
    fn looks_for(&self) -> &'static str {
        "Merges with no BY, and SQL joins with nothing relating the tables — both pair records up by accident rather than by subject"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "joins with nothing to match on"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            for merge in crate::rules::statements::merges_in(program) {
                if merge.has_by {
                    continue;
                }
                if context.is_ignored("SAFE010", &merge.datasets.join(",")) {
                    continue;
                }
                drafts.push(
                    DraftBuilder::at(
                        merge.at,
                        Evidence::UnsafeMerge {
                            datasets: merge.datasets.clone(),
                            reason: "no BY statement".to_string(),
                        },
                    )
                    .title("A merge with no BY statement".to_string())
                    .labelled(format!(
                        "{} at {}",
                        merge.datasets.join(" + "),
                        context.file_path(merge.at.file)
                    ))
                    .detail(
                        "Without BY, SAS joins the first record of one dataset to the first of \
                         the other, the second to the second, and so on. That is only correct \
                         if both are already sorted the same way and have exactly the same \
                         rows — and nothing here checks that.",
                    )
                    .remedy(
                        "Add the BY variables that identify a record, and sort both inputs by \
                         them first. If a positional join really is intended, say so in a \
                         comment, because the next reader will assume it is a mistake.",
                    )
                    .build(),
                );
            }

            /* The same mistake in SQL, which is how most joins in a study
             * written this decade are spelled. `from a, b` with nothing
             * relating them is a cartesian product — every row of one
             * against every row of the other — and the step succeeds. */
            for join in crate::rules::statements::unrelated_sql_joins(program) {
                if context.is_ignored("SAFE010", &join.tables.join(",")) {
                    continue;
                }
                drafts.push(
                    DraftBuilder::at(
                        join.at,
                        Evidence::UnsafeMerge {
                            datasets: join.tables.clone(),
                            reason: "no WHERE or ON relating the tables".to_string(),
                        },
                    )
                    .title("An SQL join with nothing to match on".to_string())
                    .labelled(format!(
                        "{} at {}",
                        join.tables.join(" + "),
                        context.file_path(join.at.file)
                    ))
                    .detail(
                        "Two tables listed in FROM with nothing relating them is a cartesian \
                         product: every row of one against every row of the other. A thousand \
                         subjects and fifty thousand events becomes fifty million rows, and \
                         the step succeeds.",
                    )
                    .remedy(
                        "Add the WHERE that relates them, or write it as a join with an ON. \
                         If the product really is wanted, say CROSS JOIN — it means the same \
                         thing and says it on purpose.",
                    )
                    .build(),
                );
            }
        }

        drafts
    }
}

/// `MERGE` where not every contributor carries `IN=`.
pub struct MergeWithoutIn;

impl Rule for MergeWithoutIn {
    fn id(&self) -> RuleId {
        RuleId::new("SAFE011")
    }
    fn name(&self) -> &'static str {
        "Merges that cannot tell which file a record came from"
    }
    fn looks_for(&self) -> &'static str {
        "Merges where no contributor is flagged, so a subject present in only one of them still produces a row"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "merges that cannot tell which side a record came from"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        // A note, not a defect. Whether the absence of a record means anything
        // is a question about the data, and only the person who wrote the step
        // can answer it.
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            for merge in crate::rules::statements::merges_in(program) {
                // A merge with no BY is SAFE010's finding, not this one.
                if !merge.has_by || merge.datasets.len() < 2 {
                    continue;
                }
                // Only when nobody asked. `merge a(in=x) b;` is how the pattern
                // is normally written on purpose: the flag goes on the side
                // whose absence means something, and the other side does not
                // need one. Firing there reported deliberate, idiomatic code,
                // which is most of the merges in any study.
                if merge.in_count > 0 {
                    continue;
                }
                if context.is_ignored("SAFE011", &merge.datasets.join(",")) {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        merge.at,
                        Evidence::UnsafeMerge {
                            datasets: merge.datasets.clone(),
                            reason: format!(
                                "{} of {} contributors carry IN=",
                                merge.in_count,
                                merge.datasets.len()
                            ),
                        },
                    )
                    .title("A merge that cannot say which side a record came from".to_string())
                    .labelled(merge.datasets.join(" + "))
                    .detail(
                        "A contributor with no IN= cannot be tested for. A subject missing from \
                         it still produces a row, carrying that side's variables as missing \
                         rather than as a fact anybody decided. Where the step already subsets \
                         on one flag, extra subjects are handled and this is the milder half: \
                         silent missing values instead of silent extra rows.",
                    )
                    .remedy(
                        "Check each one. Where the absence of a record means something — no \
                         exposure, no deviation — put IN= on it and say so in the code, rather \
                         than leaving it to whatever the data happened to contain.",
                    )
                    .build(),
                );
            }
        }

        drafts
    }
}

/// True for a name in a permanent library — not `WORK`, not a bare name.
fn is_permanent(name: &str) -> bool {
    !name.starts_with("WORK.") && name.split_once('.').is_some_and(|(lib, _)| !lib.is_empty())
}

/// Identity of a step, plus the dataset. Two steps in one program are
/// different keys even when they touch the same name.
fn step_key(context: &klew_model::StepContext, dataset: &str) -> String {
    format!(
        "{}:{}#{}",
        context.step_span.file.0, context.step_span.line_start, dataset
    )
}

/// QC010 — a QC program that looks like a copy of the program it checks.
///
/// Double programming validates something only if the two implementations are
/// independent. If the QC programmer began from a copy of the DEV program and
/// edited it, `PROC COMPARE` passes and proves nothing — the same mistake is
/// present on both sides. No other tool in this space looks for it, and it
/// reaches regulators.
///
/// Phrased as "review", never as an accusation. Shared boilerplate is real:
/// a house header, a standard libname block, the same `%include` list. The
/// finding is a prompt to look, and the wording has to stay that.
pub struct QcIndependence;

impl Rule for QcIndependence {
    fn id(&self) -> RuleId {
        RuleId::new("QC010")
    }
    fn name(&self) -> &'static str {
        "Checking programs that look copied from the program they check"
    }
    fn looks_for(&self) -> &'static str {
        "Independent checks whose code closely resembles what they are meant to be checking, so the comparison proves little"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "QC programs that resemble the code they check"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Risk
    }
    fn default_severity(&self) -> Severity {
        Severity::High
    }

    /// Says so rather than passing. A study with no comparison has no bad
    /// one, which is true and not an answer.
    fn cannot_check(&self, context: &AnalysisContext) -> Option<String> {
        crate::rules::statements::runs_no_comparison(context).then(|| {
            "this study runs no PROC COMPARE, so there was no comparison to judge".to_string()
        })
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let review = context.thresholds.get("QC010.review_ratio", 0.50);
        let notable = context.thresholds.get("QC010.notable_ratio", 0.25);
        let shingle = context.thresholds.count("QC010.shingle_tokens", 5) as usize;

        // Who writes what, so a QC program can be matched to the program that
        // produced the dataset it compares against.
        let mut written_by: BTreeMap<EntityId, EntityId> = BTreeMap::new();
        for edge in context.graph.edges() {
            if edge.kind != EdgeKind::Writes {
                continue;
            }
            written_by.entry(edge.to).or_insert(edge.from);
        }

        let mut drafts = Vec::new();

        for qc in &context.programs {
            // Identified by the PROC COMPARE itself rather than by `role`.
            // Roles are attached to entities when the report is assembled, so
            // during rule evaluation they are still `None` and a check keyed
            // on them can never fire. The comparison is also the better
            // anchor: it is the thing that is supposed to be proving
            // something.
            if !runs_proc_compare(qc) {
                continue;
            }

            // The DEV programs behind whatever this QC program reads.
            let mut counterparts: BTreeSet<EntityId> = BTreeSet::new();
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
                if ratio < notable {
                    continue;
                }
                if context.is_ignored("QC010", qc.path) {
                    continue;
                }

                let percent = (ratio * 100.0).round() as u32;
                let Some(at) = qc.parsed.facts.first().map(|f| f.span()) else {
                    continue;
                };

                drafts.push(
                    DraftBuilder::at(
                        at,
                        Evidence::QcSimilarity {
                            qc_program: qc.path.to_string(),
                            dev_program: dev.path.to_string(),
                            ratio,
                        },
                    )
                    .title(format!(
                        "{} is {percent}% the same code as {}",
                        qc.path, dev.path
                    ))
                    .labelled(format!("{} vs {} — {percent}%", qc.path, dev.path))
                    .detail(
                        "Double programming only proves something when the two implementations \
                         are independent. Where the QC program began as a copy of the one it \
                         checks, PROC COMPARE passes because the same mistake is on both sides.",
                    )
                    .remedy(
                        "Check what the shared code is. A house header, a libname block and the \
                         same %include list are legitimate and account for a lot. Shared \
                         derivation logic is not — that part needs writing again from the spec, \
                         by someone who has not read the original.",
                    )
                    .severity(if ratio >= review {
                        Severity::High
                    } else {
                        Severity::Medium
                    })
                    .build(),
                );
            }
        }

        drafts
    }
}

/// Whether a program runs `PROC COMPARE`. That is what makes it a check
/// rather than a derivation, and it is visible in the blocks without needing
/// the role classification the report attaches later.
fn runs_proc_compare(program: &crate::context::ProgramView) -> bool {
    program.parsed.blocks.iter().any(|block| {
        matches!(&block.kind, klew_sas::BlockKind::ProcStep { name } if name.eq_ignore_ascii_case("COMPARE"))
    })
}
