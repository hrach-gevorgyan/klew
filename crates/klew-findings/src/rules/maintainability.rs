//! Rules about code that will be hard to keep working.

use std::collections::{BTreeMap, BTreeSet};

use klew_lexer::TokenKind;
use klew_model::{EdgeKind, EntityKind, Evidence, FindingCategory, Resolution, RuleId, Severity};
use klew_sas::{BlockKind, Fact};

use crate::{
    context::AnalysisContext,
    rule::{Draft, DraftBuilder, Rule},
    rules::risk::first_span_of,
};

/// DUP001 — the same block in more than one place.
pub struct DuplicatedBlock;

impl Rule for DuplicatedBlock {
    fn id(&self) -> RuleId {
        RuleId::new("DUP001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        context
            .clones
            .iter()
            .filter_map(|group| {
                let first = group.occurrences.first()?;
                let places: Vec<String> = group
                    .occurrences
                    .iter()
                    .map(|o| format!("{}:{}", context.file_path(o.file), o.span.line_start))
                    .collect();

                // Cost formula from RULES-CATALOG, deliberately conservative:
                // only the copies beyond the first are avoidable work.
                let lines: u32 = group
                    .occurrences
                    .iter()
                    .map(|o| o.span.line_end.saturating_sub(o.span.line_start) + 1)
                    .max()
                    .unwrap_or(0);
                let copies = group.occurrences.len().saturating_sub(1) as f32;
                let cost = lines as f32 * copies * context.maintenance_factor;

                let mut draft = DraftBuilder::at(
                    first.span,
                    Evidence::Duplication {
                        clone_group: group.id,
                        token_count: group.token_count,
                        occurrences: group.occurrences.len() as u32,
                    },
                )
                .title(format!(
                    "{}-token block duplicated in {} places",
                    group.token_count,
                    group.occurrences.len()
                ))
                .detail(format!(
                    "The same {}-token block appears at {}. A change to one copy has to be \
                     made to all of them, and the copies drift apart when it is not.",
                    group.token_count,
                    places.join(", ")
                ))
                .cost_hours(cost)
                .severity(
                    if group.occurrences.len() > 2 || group.token_count > 150 {
                        Severity::High
                    } else {
                        Severity::Medium
                    },
                );

                for occurrence in group.occurrences.iter().skip(1) {
                    draft = draft.also_at(occurrence.span);
                }
                Some(draft.build())
            })
            .collect()
    }
}

/// DEAD001 — defined and never called *here*.
pub struct DeadMacro;

impl Rule for DeadMacro {
    fn id(&self) -> RuleId {
        RuleId::new("DEAD001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // A macro invoked as `%&report` produces no literal call token, so
        // Klew cannot see the call at all. The wording has to hold that open
        // rather than assert the macro is dead — see clean_study.
        let called: BTreeSet<_> = context
            .graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::Calls)
            .map(|e| e.to)
            .collect();

        // A macro name passed as an argument — `%standard_output(report=ae_body)`
        // then invoked as `%&report` — is a call Klew cannot see as one. Naming
        // it dead would be wrong, and on well-written code that indirection is
        // exactly the pattern a wrapper macro uses.
        let passed_by_name = names_in_macro_arguments(context);
        let named_in_strings = macro_names_in_strings(context);

        context
            .graph
            .entities()
            .iter()
            .filter(|entity| entity.kind == EntityKind::Macro && !entity.is_external)
            .filter(|entity| !called.contains(&entity.id))
            .filter(|entity| !passed_by_name.contains(&entity.name))
            .filter(|entity| !named_in_strings.contains(&entity.name))
            .filter(|entity| !context.is_ignored("DEAD001", &entity.name))
            .filter_map(|entity| {
                let span = entity.defined_at?;
                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::DeadMacro {
                            name: entity.name.clone(),
                            defined_at: span,
                        },
                    )
                    .title(format!("No call found to %{}", entity.name))
                    .detail(format!(
                        "%{} is defined at {}:{} and nothing in the scanned project calls \
                         it by name. It may still be called from outside the project, or \
                         indirectly through a macro variable, which Klew cannot see.",
                        entity.name,
                        context.file_path(span.file),
                        span.line_start
                    ))
                    .about(entity.id)
                    .build(),
                )
            })
            .collect()
    }
}

/// DEAD002 — written and never read.
pub struct OrphanedOutput;

impl Rule for OrphanedOutput {
    fn id(&self) -> RuleId {
        RuleId::new("DEAD002")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let read: BTreeSet<_> = context
            .graph
            .edges()
            .iter()
            .filter(|e| e.kind == EdgeKind::Reads)
            .map(|e| e.to)
            .collect();

        let mut seen = BTreeSet::new();
        let mut drafts = Vec::new();

        for edge in context.graph.edges() {
            if edge.kind != EdgeKind::Writes || read.contains(&edge.to) {
                continue;
            }
            let Some(dataset) = context.graph.entity(edge.to) else {
                continue;
            };
            // Saying "written and never read" about a name Klew could not resolve
            // claims to know something it does not: the reads could be anywhere.
            // TRACE001 already reports the gap.
            if !matches!(
                dataset.resolution,
                Resolution::Literal | Resolution::ResolvedMacroVar { .. }
            ) {
                continue;
            }
            if !seen.insert(edge.to) || context.is_ignored("DEAD002", &dataset.name) {
                continue;
            }

            drafts.push(
                DraftBuilder::at(edge.at, Evidence::OrphanedOutput { dataset: edge.to })
                    .title(format!("{} is written and never read", dataset.name))
                    .detail(format!(
                        "{} is produced at {}:{} and nothing in the project reads it. That \
                         is expected for a final deliverable, and worth checking otherwise.",
                        dataset.name,
                        context.file_path(edge.at.file),
                        edge.at.line_start
                    ))
                    .about(edge.to)
                    .build(),
            );
        }

        drafts
    }
}

/// DEAD003 — a macro variable assigned and never referenced.
pub struct UnusedMacroVariable;

impl Rule for UnusedMacroVariable {
    fn id(&self) -> RuleId {
        RuleId::new("DEAD003")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // Assignments and uses are separate facts, so this is answered from
        // the facts rather than the graph, where both are one edge kind.
        let mut assigned: BTreeMap<String, klew_model::SourceSpan> = BTreeMap::new();
        let mut used: BTreeSet<String> = BTreeSet::new();

        for program in &context.programs {
            for fact in &program.parsed.facts {
                match fact {
                    Fact::AssignsMacroVar { name, at, .. } => {
                        assigned.entry(name.to_ascii_uppercase()).or_insert(*at);
                    }
                    Fact::UsesMacroVar { name, .. } => {
                        used.insert(name.to_ascii_uppercase());
                    }
                    _ => {}
                }
            }
        }

        assigned
            .into_iter()
            .filter(|(name, _)| !used.contains(name))
            .filter(|(name, _)| !context.is_ignored("DEAD003", name))
            .map(|(name, at)| {
                DraftBuilder::at(at, Evidence::UnusedMacroVariable { name: name.clone() })
                    .title(format!("&{name} is assigned and never used"))
                    .detail(format!(
                        "&{name} is set at {}:{} and never referenced in the scanned \
                         project. It may be read by code outside it.",
                        context.file_path(at.file),
                        at.line_start
                    ))
                    .build()
            })
            .collect()
    }
}

/// HARD001 — the most common reason a study will not run elsewhere.
pub struct HardcodedPath;

impl Rule for HardcodedPath {
    fn id(&self) -> RuleId {
        RuleId::new("HARD001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            for (span, path) in
                klew_metrics::hardcoded_path_spans(&program.lexed.tokens, &program.lexed.source)
            {
                drafts.push(
                    DraftBuilder::at(span, Evidence::HardcodedPath { path: path.clone() })
                        .title(format!("Hardcoded path in {}", program.path))
                        .detail(format!(
                            "{}:{} contains the absolute path `{path}`. The study will not \
                             run anywhere that path does not exist, which is the most \
                             common reason a handover fails.",
                            program.path, span.line_start
                        ))
                        .about(program.entity)
                        .build(),
                );
            }
        }

        drafts
    }
}

/// HARD002 — a numeric literal in a condition where a macro variable would be
/// expected. Ships disabled: the catalog is explicit that this has a high
/// false-positive rate, and a rule nobody trusts costs more than it finds.
pub struct HardcodedThreshold;

impl Rule for HardcodedThreshold {
    fn id(&self) -> RuleId {
        RuleId::new("HARD002")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            let tokens = &program.lexed.tokens;
            let source = &program.lexed.source;

            for (index, token) in tokens.iter().enumerate() {
                if token.kind != TokenKind::Number {
                    continue;
                }
                // Narrow on purpose: a number immediately after a comparison
                // operator, inside a statement that began with `if`. 0 and 1
                // are excluded — they are flags, not thresholds.
                let text = token.text(source);
                if matches!(text, "0" | "1" | "0.0" | "1.0") {
                    continue;
                }
                let Some(previous) = tokens[..index].iter().rev().find(|t| !t.is_trivia()) else {
                    continue;
                };
                if !matches!(previous.text(source), ">" | "<" | ">=" | "<=" | "=") {
                    continue;
                }
                if !in_condition(tokens, source, index) {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        token.span,
                        Evidence::HardcodedThreshold {
                            literal: text.to_string(),
                            context: "conditional expression".to_string(),
                        },
                    )
                    .title(format!("Hardcoded threshold {text} in {}", program.path))
                    .detail(format!(
                        "{}:{} compares against the literal {text}. If that value is a \
                         clinical threshold it belongs in one place, not spread through \
                         the derivations.",
                        program.path, token.span.line_start
                    ))
                    .about(program.entity)
                    .build(),
                );
            }
        }

        drafts
    }
}

/// Whether the statement containing this token started with `if` or `where`.
fn in_condition(tokens: &[klew_lexer::Token], source: &str, index: usize) -> bool {
    tokens[..index]
        .iter()
        .rev()
        .take_while(|t| t.kind != TokenKind::Semicolon)
        .filter(|t| !t.is_trivia())
        .last()
        .map(|t| {
            let text = t.text(source).to_ascii_lowercase();
            text == "if" || text == "where"
        })
        .unwrap_or(false)
}

/// MAINT001 — a macro with more parameters than anyone can hold in mind.
pub struct ExcessiveParameters;

impl Rule for ExcessiveParameters {
    fn id(&self) -> RuleId {
        RuleId::new("MAINT001")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context.thresholds.count("MAINT001.max_params", 10);
        let mut drafts = Vec::new();

        for program in &context.programs {
            for block in macro_blocks(&program.parsed.blocks) {
                let BlockKind::MacroDef { name, params } = &block.kind else {
                    continue;
                };
                let count = params.len() as u32;
                if count <= threshold {
                    continue;
                }

                drafts.push(
                    DraftBuilder::at(
                        block.span,
                        Evidence::ExcessiveParameters { count, threshold },
                    )
                    .title(format!("%{name} takes {count} parameters"))
                    .detail(format!(
                        "%{name} at {}:{} has {count} parameters against a threshold of \
                         {threshold}. Every caller has to get all of them right.",
                        program.path, block.span.line_start
                    ))
                    .build(),
                );
            }
        }

        drafts
    }
}

/// MAINT002 — nesting deep enough that the reader loses the thread.
pub struct DeepNesting;

impl Rule for DeepNesting {
    fn id(&self) -> RuleId {
        RuleId::new("MAINT002")
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let threshold = context.thresholds.count("MAINT002.max_nesting_depth", 5);

        context
            .programs
            .iter()
            .filter_map(|program| {
                let metrics = context.metrics_of(program.entity)?;
                if metrics.max_nesting_depth <= threshold {
                    return None;
                }
                let span = first_span_of(context, program.file)?;

                Some(
                    DraftBuilder::at(
                        span,
                        Evidence::DeepNesting {
                            depth: metrics.max_nesting_depth,
                            threshold,
                        },
                    )
                    .title(format!(
                        "{} nests {} levels deep",
                        program.path, metrics.max_nesting_depth
                    ))
                    .detail(format!(
                        "{} reaches a nesting depth of {} against a threshold of \
                         {threshold}. Deeply nested logic is hard to read and harder to \
                         change safely.",
                        program.path, metrics.max_nesting_depth
                    ))
                    .severity(if metrics.max_nesting_depth >= threshold * 2 {
                        Severity::Medium
                    } else {
                        Severity::Low
                    })
                    .about(program.entity)
                    .build(),
                )
            })
            .collect()
    }
}

fn macro_blocks(blocks: &[klew_sas::Block]) -> Vec<&klew_sas::Block> {
    let mut out = Vec::new();
    fn walk<'a>(blocks: &'a [klew_sas::Block], out: &mut Vec<&'a klew_sas::Block>) {
        for block in blocks {
            if matches!(block.kind, BlockKind::MacroDef { .. }) {
                out.push(block);
            }
            walk(&block.children, out);
        }
    }
    walk(blocks, &mut out);
    out
}

/// Bare words appearing inside a macro call's argument list, uppercased.
///
/// Deliberately broad: over-suppressing DEAD001 costs a missed dead macro,
/// while under-suppressing it means asserting that working code is dead. The
/// second is far more expensive to the tool's credibility.
fn names_in_macro_arguments(context: &AnalysisContext) -> BTreeSet<String> {
    let mut out = BTreeSet::new();

    for program in &context.programs {
        let tokens = &program.lexed.tokens;
        let source = &program.lexed.source;
        let mut index = 0;

        while index < tokens.len() {
            if tokens[index].kind != TokenKind::MacroCall {
                index += 1;
                continue;
            }
            let Some(open) = tokens[index + 1..].iter().position(|t| !t.is_trivia()) else {
                break;
            };
            let open = index + 1 + open;
            if tokens[open].text(source) != "(" {
                index += 1;
                continue;
            }

            let mut depth = 0usize;
            let mut cursor = open;
            while cursor < tokens.len() {
                match tokens[cursor].text(source) {
                    "(" => depth += 1,
                    ")" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ if tokens[cursor].kind == TokenKind::Word => {
                        out.insert(tokens[cursor].text(source).to_ascii_uppercase());
                    }
                    _ => {}
                }
                cursor += 1;
            }
            index = cursor.max(index + 1);
        }
    }

    out
}

/// Macro names written inside string literals, uppercased.
///
/// `call execute(cats('%build_one(domain=', domain, ');'))` calls the macro
/// through generated code. Klew cannot follow that — it says so with a
/// diagnostic — but it must not then turn round and call the macro dead.
fn macro_names_in_strings(context: &AnalysisContext) -> BTreeSet<String> {
    let mut out = BTreeSet::new();

    for program in &context.programs {
        let source = &program.lexed.source;
        for token in program.lexed.tokens.iter() {
            if !matches!(token.kind, TokenKind::Str { .. }) {
                continue;
            }
            let text = token.text(source);
            let bytes = text.as_bytes();
            let mut index = 0;

            while index < bytes.len() {
                if bytes[index] != b'%' {
                    index += 1;
                    continue;
                }
                let start = index + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                if end > start {
                    out.insert(text[start..end].to_ascii_uppercase());
                }
                index = end.max(index + 1);
            }
        }
    }

    out
}
