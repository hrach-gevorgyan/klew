//! Rules about what Klew could and could not verify.

use std::collections::BTreeSet;

use klew_model::{
    EdgeKind, EntityKind, Evidence, FindingCategory, Resolution, RuleId, Severity,
    UnresolvableReason,
};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// TRACE001 — a dataset name that could not be resolved, so lineage through it
/// cannot be verified.
///
/// The finding that most directly serves an audit, and the one that turns the
/// project's hardest limitation into its most useful output.
pub struct UnresolvableReference;

impl Rule for UnresolvableReference {
    fn id(&self) -> RuleId {
        RuleId::new("TRACE001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn default_severity(&self) -> Severity {
        Severity::High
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

            let direction = if edge.kind == EdgeKind::Reads {
                "read"
            } else {
                "written"
            };
            let file = context.file_path(edge.at.file);

            drafts.push(
                DraftBuilder::at(
                    edge.at,
                    Evidence::UnresolvableReference {
                        raw_text: raw_text.clone(),
                        reason: *reason,
                    },
                )
                .title(format!("Unresolvable dataset reference `{raw_text}`"))
                .detail(format!(
                    "The dataset {direction} at {file}:{} is named `{raw_text}`, which \
                     {}. Lineage through this reference cannot be verified.",
                    edge.at.line_start,
                    explain(*reason),
                ))
                // A name from a control table is a real lineage gap. A study
                // root read from the environment is recommended practice, and
                // ranking the two the same would train people to ignore both.
                .severity(match reason {
                    UnresolvableReason::SysfuncComputed => Severity::Low,
                    UnresolvableReason::ConditionalAssignment => Severity::Medium,
                    _ => Severity::High,
                })
                .about(edge.to)
                .build(),
            );
        }

        drafts
    }
}

fn explain(reason: UnresolvableReason) -> &'static str {
    match reason {
        UnresolvableReason::CallSymput => {
            "is set from data at run time by call symput, so its value is not in the source"
        }
        UnresolvableReason::SysfuncComputed => {
            "is computed at run time by a macro function such as %sysfunc or %sysget"
        }
        UnresolvableReason::ConditionalAssignment => {
            "is assigned inside a %if, so which value applies depends on the run"
        }
        UnresolvableReason::UnknownMacroVariable => {
            "uses a macro variable that is never assigned anywhere in the project"
        }
        UnresolvableReason::RuntimeMacroVariable => {
            "needs macro resolution Klew does not perform, such as && or a loop variable"
        }
        _ => "could not be resolved statically",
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
                    .title(format!("Include outside the project: {}", target.raw_name))
                    .detail(format!(
                        "{including}:{} includes `{}`, which is outside the scanned project. \
                         That code is not versioned or reviewed with this study, so it can \
                         change underneath it.",
                        edge.at.line_start, target.raw_name
                    ))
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
                .title(format!("Call to undefined macro %{}", target.name))
                .detail(format!(
                    "{caller}:{} calls %{}, which is not defined anywhere in the scanned \
                     project. It may come from an autocall library or a compiled catalog \
                     Klew was not pointed at, or the name may be a typo.",
                    edge.at.line_start, target.name
                ))
                .about(edge.to)
                .build(),
            );
        }

        drafts
    }
}

/// TRACE004 — the project's true input boundary.
pub struct ExternalInput;

impl Rule for ExternalInput {
    fn id(&self) -> RuleId {
        RuleId::new("TRACE004")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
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
                    .title(format!("{} enters the project from outside", dataset.name))
                    .detail(format!(
                        "{} is read by this project but never written in it, so it is one \
                         of the study's inputs. Usually expected for raw or external data; \
                         worth confirming that is what it is.",
                        dataset.name
                    ))
                    .about(edge.to)
                    .build(),
            );
        }

        drafts
    }
}
