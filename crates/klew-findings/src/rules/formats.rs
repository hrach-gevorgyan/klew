//! Rules about `PROC FORMAT` entries.
//!
//! Formats decide what a table *says*. A format defined twice with different
//! labels is one of the hardest defects in a study to find by reading, because
//! each file is correct on its own — only the pair is wrong, and which one
//! wins depends on run order.

use std::collections::{BTreeMap, BTreeSet};

use klew_model::{EntityKind, Evidence, FindingCategory, RuleId, Severity, SourceSpan};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
};

/// FMT001 — the same format name defined in more than one place.
pub struct DuplicateFormat;

impl Rule for DuplicateFormat {
    fn id(&self) -> RuleId {
        RuleId::new("FMT001")
    }
    fn name(&self) -> &'static str {
        "Same format name defined twice with different values"
    }
    fn looks_for(&self) -> &'static str {
        "The same format defined twice with different contents, where which one applies depends on load order"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "formats defined more than once"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // Where each format name is defined, and what each definition says.
        //
        // The contents are the point. This rule used to report any name with
        // more than one definition, and its remedy then asked the reader to
        // "compare the value lists" — the tool naming a check and handing it
        // back. A shared catalogue included from two places, or a `proc
        // format` repeated so a program can be submitted on its own, is
        // ordinary: nothing depends on which one runs last, because they say
        // the same thing.
        let mut sites: BTreeMap<String, Vec<(SourceSpan, u64)>> = BTreeMap::new();

        for fact in context.programs.iter().flat_map(|p| p.parsed.facts.iter()) {
            if let klew_sas::Fact::DefinesFormat {
                name, at, content, ..
            } = fact
            {
                sites
                    .entry(name.to_ascii_uppercase())
                    .or_default()
                    .push((*at, *content));
            }
        }

        sites
            .into_iter()
            // Two definitions that agree are not a disagreement, however many
            // times the format is defined.
            .filter(|(_, defs)| {
                defs.iter()
                    .map(|(_, content)| *content)
                    .collect::<BTreeSet<_>>()
                    .len()
                    > 1
            })
            .filter(|(name, _)| !context.is_ignored("FMT001", name))
            .map(|(name, mut defs)| {
                defs.sort_by_key(|(s, _)| (s.file.0, s.line_start));
                let spans: Vec<SourceSpan> = defs.iter().map(|(s, _)| *s).collect();
                let places: Vec<String> = spans
                    .iter()
                    .map(|s| format!("{}:{}", context.file_path(s.file), s.line_start))
                    .collect();

                let mut draft = DraftBuilder::at(
                    spans[0],
                    Evidence::DuplicateFormat {
                        name: name.clone(),
                        definitions: spans.clone(),
                    },
                )
                .title(format!("The format {name} is defined two different ways"))
                .labelled(format!("{name} — {}", places.join(", ")))
                .detail(
                    "The definitions do not agree, so whichever runs last is the one a table \
                     uses and what the output says depends on run order rather than on the \
                     spec. Each file reads correctly on its own, which is what makes this \
                     hard to find.",
                )
                .remedy(
                    "Open both and decide which is right. The outputs already built with each \
                     are labelled differently, so this is a question about what has shipped \
                     as well as about the code.",
                );

                for span in spans.iter().skip(1) {
                    draft = draft.also_at(*span);
                }
                draft.build()
            })
            .collect()
    }
}

/// FMT002 — a format used but defined nowhere in the project.
///
/// Ships enabled but Info: a study that relies on a site-wide format catalog
/// is doing something normal, and Klew cannot see that catalog. The finding
/// is here so the dependency is *stated*, not so anyone changes it.
pub struct UndefinedFormat;

impl Rule for UndefinedFormat {
    fn id(&self) -> RuleId {
        RuleId::new("FMT002")
    }
    fn name(&self) -> &'static str {
        "Format used but never defined in this study"
    }
    fn looks_for(&self) -> &'static str {
        "Formats applied to data that are not created anywhere in this study"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "formats used but not defined here"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Traceability
    }
    fn kind(&self) -> klew_model::FindingKind {
        klew_model::FindingKind::Limitation
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .graph
            .entities()
            .iter()
            .filter(|e| e.kind == EntityKind::Format && e.is_external)
            .filter(|e| !context.is_ignored("FMT002", &e.name))
            .filter_map(|entity| {
                let span = entity.defined_at.or_else(|| {
                    context
                        .graph
                        .edges()
                        .iter()
                        .find(|e| e.to == entity.id)
                        .map(|e| e.at)
                })?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::UndefinedFormat {
                            name: entity.name.clone(),
                        },
                    )
                    .title(format!(
                        "The format {} is used but not defined here",
                        entity.name
                    ))
                    .labelled(entity.name.clone())
                    .detail(
                        "Defined somewhere Klew was not pointed at — a site-wide catalog, or \
                         an autoexec. Normal, and worth knowing: whoever owns that catalog can \
                         change what this study's outputs say without touching this code.",
                    )
                    .remedy(
                        "Nothing to fix if the catalog is a controlled standard. If it is not, \
                         record which version was used, the way you would for any other input.",
                    )
                    .about(entity.id)
                    .build(),
                )
            })
            .collect()
    }
}
