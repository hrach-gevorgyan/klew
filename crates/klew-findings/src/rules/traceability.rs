//! Rules about what Klew could and could not verify.

use std::collections::BTreeSet;

use klew_model::{
    EdgeKind, EntityKind, Evidence, FindingCategory, FindingKind, Resolution, RuleId, Severity,
    UnresolvableReason,
};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// TRACE001 — a dataset name Klew could not work out, so the lineage picture
/// has a gap here.
///
/// This is a limitation, not a defect. The code is very likely correct; Klew
/// simply cannot see through a name that is assembled at run time. It reports
/// it so nobody mistakes a gap in the diagram for an absence of data flow, and
/// so an auditor asking "where does this come from" gets a straight answer.
pub struct UnresolvableReference;

impl Rule for UnresolvableReference {
    fn id(&self) -> RuleId {
        RuleId::new("TRACE001")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "dataset names that could not be followed"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn kind(&self) -> FindingKind {
        FindingKind::Limitation
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for edge in context.graph.edges() {
            if !matches!(edge.kind, EdgeKind::Reads | EdgeKind::Writes) {
                continue;
            }
            let Resolution::Unresolvable { raw_text, reason } = &edge.resolution else {
                continue;
            };

            drafts.push(
                DraftBuilder::at(
                    edge.at,
                    Evidence::UnresolvableReference {
                        raw_text: raw_text.clone(),
                        reason: *reason,
                    },
                )
                .title(format!(
                    "The dataset name `{raw_text}` is built while the job runs"
                ))
                // The reason goes on the row. References on one card break for
                // different reasons — a %do index, a CALL SYMPUT, a variable
                // never set — and heading them all with the first one's
                // explanation is wrong for the rest (D035).
                .labelled(format!("{raw_text} — {}", short_reason(*reason)))
                .detail(
                    "The name is only known while the job runs. Lineage stops here: the flow \
                     is real, it just cannot be traced from the source.",
                )
                .remedy(remedy_for(*reason))
                .about(edge.to)
                .build(),
            );
        }

        drafts
    }
}

/// The reason in a few words, for the row it belongs to.
///
/// Replaces a full-sentence explanation that used to head the card. On an
/// aggregated card that sentence described the first reference and was simply
/// wrong about the others — `broken_study` has four on one card with four
/// different reasons (D035).
fn short_reason(reason: UnresolvableReason) -> &'static str {
    match reason {
        UnresolvableReason::CallSymput => "set by call symput",
        UnresolvableReason::SysfuncComputed => "computed by %sysfunc",
        UnresolvableReason::ConditionalAssignment => "depends on a branch",
        UnresolvableReason::UnknownMacroVariable => "never given a value",
        UnresolvableReason::RuntimeMacroVariable => "built at run time",
        _ => "not resolvable from source",
    }
}

/// The point of splitting this out: only one of these reasons is worth acting
/// on. Telling someone to "fix" a `call symput` they wrote on purpose is how a
/// report loses credibility.
fn remedy_for(reason: UnresolvableReason) -> &'static str {
    match reason {
        UnresolvableReason::UnknownMacroVariable => {
            "Worth a look: this macro variable is never assigned in the scanned code. Either it \
             comes from an autoexec or a calling job outside this folder, or the name is a typo \
             and the step is reading an empty dataset."
        }
        UnresolvableReason::ConditionalAssignment => {
            "Nothing to fix. If this study needs documented lineage, note in the program header \
             which value applies to which run."
        }
        _ => {
            "Nothing to fix. If someone needs the lineage here proven, the answer is a log from \
             a real run — static analysis cannot supply it."
        }
    }
}

/// TRACE002 — the study depends on code that is not versioned with it.
pub struct ExternalInclude;

impl Rule for ExternalInclude {
    fn id(&self) -> RuleId {
        RuleId::new("TRACE002")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .graph
            .edges()
            .iter()
            .filter(|edge| edge.kind == EdgeKind::Includes)
            .filter_map(|edge| {
                let target = context.graph.entity(edge.to)?;
                if target.kind != EntityKind::ExternalFile {
                    return None;
                }

                let including = context.file_path(edge.at.file);
                Some(
                    DraftBuilder::at(
                        edge.at,
                        Evidence::ExternalInclude {
                            target: target.raw_name.clone(),
                        },
                    )
                    .title(format!(
                        "This study runs code from outside it: {}",
                        target.raw_name
                    ))
                    .detail(format!(
                        "Line {} of {including} pulls in `{}`, which lives outside the folder \
                         being audited. Whoever owns that file can change it without touching \
                         this study, and a rerun a year from now may not do what it does today.",
                        edge.at.line_start, target.raw_name
                    ))
                    .remedy(
                        "Either copy the file into the study and include it from there, or \
                         record which version it was in the program header. If it is a shared \
                         standard macro library, that is normal — say so in the header so the \
                         next reader does not have to work it out.",
                    )
                    .about(edge.to)
                    .build(),
                )
            })
            .collect()
    }
}

/// TRACE003 — a macro called but defined nowhere Klew was pointed at.
pub struct UndefinedMacro;

impl Rule for UndefinedMacro {
    fn id(&self) -> RuleId {
        RuleId::new("TRACE003")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut drafts = Vec::new();

        for edge in context.graph.edges() {
            if edge.kind != EdgeKind::Calls {
                continue;
            }
            let Some(target) = context.graph.entity(edge.to) else {
                continue;
            };
            if target.defined_at.is_some() || !seen.insert(target.name.clone()) {
                continue;
            }

            let caller = context.file_path(edge.at.file);
            drafts.push(
                DraftBuilder::at(
                    edge.at,
                    Evidence::UndefinedMacro {
                        name: target.name.clone(),
                    },
                )
                .title(format!("%{} is called but never defined here", target.name))
                .detail(format!(
                    "Line {} of {caller} calls %{}, and no %macro of that name is defined in \
                     this folder. Usually an autocall library or a compiled catalog; \
                     occasionally a typo, which SAS runs past leaving the work half done.",
                    edge.at.line_start, target.name
                ))
                .remedy(format!(
                    "Check whether %{} is one of your standard macros. If so, scan that folder \
                     too. If not, this is a typo worth fixing.",
                    target.name
                ))
                .about(edge.to)
                .build(),
            );
        }

        drafts
    }
}

/// TRACE004 — the datasets this study starts from.
///
/// Not a defect and never was. It is the answer to "what does this study take
/// as given", which is a question worth being able to answer quickly, so it is
/// reported as a fact about the project rather than as something to fix.
pub struct ExternalInput;

impl Rule for ExternalInput {
    fn id(&self) -> RuleId {
        RuleId::new("TRACE004")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "starting inputs to this study"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn kind(&self) -> FindingKind {
        FindingKind::Limitation
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let written: BTreeSet<_> = context
            .graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::Writes)
            .map(|e| e.to)
            .collect();

        let mut seen: BTreeSet<klew_model::EntityId> = BTreeSet::new();
        let mut drafts = Vec::new();

        for edge in context.graph.edges() {
            if edge.kind != EdgeKind::Reads || written.contains(&edge.to) {
                continue;
            }
            let Some(dataset) = context.graph.entity(edge.to) else {
                continue;
            };
            // An unresolvable name is TRACE001's business; reporting it here
            // as well would double-count the same gap.
            if !matches!(dataset.resolution, Resolution::Literal)
                || !seen.insert(edge.to)
                || context.is_ignored("TRACE004", &dataset.name)
            {
                continue;
            }

            drafts.push(
                DraftBuilder::at(edge.at, Evidence::ExternalInput { dataset: edge.to })
                    .title(format!(
                        "{} is a starting input to this study",
                        dataset.name
                    ))
                    .labelled(dataset.name.clone())
                    // Deliberately not naming the dataset: this text heads a
                    // card that may stand for one input or fourteen, and the
                    // rows below it carry the names.
                    .detail(
                        "Read by this study and created somewhere else — raw data, a transfer, \
                         another study area, or a library set up before this code runs.",
                    )
                    .remedy(
                        "Nothing to fix if that is expected. If you thought this study built \
                         this dataset, then the program that builds it is missing from the \
                         folder you scanned.",
                    )
                    .about(edge.to)
                    .build(),
            );
        }

        drafts
    }
}
