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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "blocks of duplicated code"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        // What lifts a clone from Medium to High: copied a third time, or big
        // enough that the copies are certain to drift. Configurable like every
        // other threshold rather than baked in (D029).
        let copies_threshold = context.thresholds.count("DUP001.max_copies", 2) as usize;
        let tokens_threshold = context.thresholds.count("DUP001.large_clone_tokens", 150);

        context
            .clones
            .iter()
            .filter_map(|group| {
                let first = group.occurrences.first()?;
                // The occurrences are on the card as rows (D022), so the detail
                // no longer lists them inline.
                // Kept after cost estimation was removed (D019): "the same ~23
                // lines" is what makes the finding recognisable in a list.
                // "the same 187 tokens" is not.
                let lines: u32 = group
                    .occurrences
                    .iter()
                    .map(|o| o.span.line_end.saturating_sub(o.span.line_start) + 1)
                    .max()
                    .unwrap_or(0);

                let mut draft = DraftBuilder::at(
                    first.span,
                    Evidence::Duplication {
                        clone_group: group.id,
                        token_count: group.token_count,
                        occurrences: group.occurrences.len() as u32,
                    },
                )
                .title(format!(
                    "The same ~{lines} lines of code appear in {} places",
                    group.occurrences.len()
                ))
                // Generic. This card stands for every clone group in the
                // study, so a count taken from one of them is wrong on the
                // others — the per-group counts are the rows (D035).
                .detail(
                    "When a spec changes, every copy has to be edited. The one that gets \
                     missed is the most common source of two outputs that disagree.",
                )
                .remedy(
                    "Pull the block into one macro and call it from each place. If the copies \
                     already differ slightly, the differences are the parameters.",
                )
                .severity(
                    if group.occurrences.len() > copies_threshold
                        || group.token_count > tokens_threshold
                    {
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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "macros nothing calls"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Low
    }

    /// Names any file whose macros are *all* dead. That is a file to retire,
    /// which is a different job from checking macros one at a time — and the
    /// reason to aggregate this rule project-wide rather than per file.
    fn summary(
        &self,
        instances: &[klew_model::FindingInstance],
        context: &AnalysisContext,
    ) -> Option<String> {
        let mut dead_per_file: BTreeMap<klew_model::FileId, usize> = BTreeMap::new();
        for instance in instances {
            *dead_per_file.entry(instance.at.file).or_default() += 1;
        }

        // Macros defined in each file, from the graph rather than the
        // findings — a file with one live macro must not be named.
        let mut defined_per_file: BTreeMap<klew_model::FileId, usize> = BTreeMap::new();
        for entity in context.graph.entities() {
            if entity.kind == EntityKind::Macro && !entity.is_external {
                if let Some(span) = entity.defined_at {
                    *defined_per_file.entry(span.file).or_default() += 1;
                }
            }
        }

        let mut whole: Vec<String> = dead_per_file
            .iter()
            .filter(|(file, dead)| defined_per_file.get(file) == Some(dead))
            .map(|(file, dead)| format!("{} ({dead} of {dead})", context.file_path(*file)))
            .collect();
        whole.sort();

        match whole.len() {
            0 => None,
            1 => Some(format!(
                "{} is entirely unused — check, then retire the file.",
                whole[0]
            )),
            _ => Some(format!(
                "{} are entirely unused — check, then retire them.",
                whole.join(", ")
            )),
        }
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
                    .title(format!("Nothing here calls %{}", entity.name))
                    .labelled(format!("%{}", entity.name))
                    .detail(
                        "Defined here and called by no program in this folder. Either left \
                         over, or called from outside it — a job elsewhere, or indirectly \
                         through %&name.",
                    )
                    .remedy(
                        "Search the wider study area for each name before deleting it. If \
                         nothing turns up, delete it — an unused macro that still compiles is \
                         one more thing a reviewer has to read and rule out.",
                    )
                    .about(entity.id)
                    .build(),
                )
            })
            .collect()
    }
}

/// DEAD002 — written and never read.
///
/// Deliberately quiet. The three normal explanations — a deliverable, a QC or
/// debug dataset, and a dataset the next study area picks up — are all fine,
/// so this can only ever be a question, never an assertion. Ranking it any
/// higher trains people to skim past the list it sits in.
pub struct OrphanedOutput;

impl Rule for OrphanedOutput {
    fn id(&self) -> RuleId {
        RuleId::new("DEAD002")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "datasets created but nothing uses"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Info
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
            // A deliverable is *by definition* written and never read — that is
            // what makes it the study's output. Firing here would put a finding
            // on every table, listing and figure the study produces.
            if dataset.kind != EntityKind::Dataset {
                continue;
            }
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
                    .title(format!(
                        "{} is created but nothing here uses it",
                        dataset.name
                    ))
                    .labelled(dataset.name.clone())
                    .detail(
                        "Created here and read by nothing else. Normally a final deliverable, \
                         a QC or debug dataset, or something the next study area picks up — \
                         all fine.",
                    )
                    .remedy(
                        "Only worth acting on if it is none of those. A leftover work dataset \
                         from an earlier version costs run time and invites someone to read it \
                         by mistake.",
                    )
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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "macro variables set and never used"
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
                    .title(format!("&{name} is set but never used"))
                    .labelled(format!("&{name}"))
                    .detail(format!(
                        "Set with a %let and never read back. Often a leftover; occasionally \
                         the place that should use it has a typo in the name.{}",
                        "",
                    ))
                    // Named generically: the card covers every unused macro
                    // variable, and each row already names its own (D035).
                    .remedy(
                        "Check whether something nearby was meant to use each one. If not, \
                         delete the %let.",
                    )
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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "hardcoded paths"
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
                        .title(format!(
                            "This path only exists on one machine: {}",
                            short_path(&path)
                        ))
                        .labelled(path.clone())
                        .detail(
                            "On another machine, on the validation server, or after a folder \
                             move, these fail — or worse, silently point at the wrong data.",
                        )
                        .remedy(
                            "Set the root once in a %let at the top of the study (or in the \
                             autoexec) and build this path from it, so moving the study means \
                             changing one line.",
                        )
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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerFile
    }
    fn thing(&self) -> &'static str {
        "hardcoded thresholds"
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
                    .title(format!(
                        "The number {text} is written directly into a condition"
                    ))
                    .detail(format!(
                        "Line {} compares against {text}. If that is a clinical cut-off, it \
                         probably appears in other programs too, and a protocol amendment then \
                         has to find every copy.",
                        token.span.line_start
                    ))
                    .remedy(format!(
                        "If {text} is a real threshold, move it to a %let near the top and use \
                         the macro variable here. If it is a row count or an array bound, \
                         ignore this — the rule cannot tell the difference, which is why it \
                         ships switched off."
                    ))
                    .about(program.entity)
                    .build(),
                );
            }
        }

        drafts
    }
}

/// Trims a long path to its tail for use in a title, where the interesting
/// part is the end and the full text is one line below anyway.
fn short_path(path: &str) -> String {
    const MAX: usize = 40;
    if path.chars().count() <= MAX {
        return path.to_string();
    }
    let tail: String = path
        .chars()
        .rev()
        .take(MAX - 1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerFile
    }
    fn thing(&self) -> &'static str {
        "macros with too many parameters"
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
                        "Defined at line {} of {}. Every call site has to get all {count} \
                         right, and with this many it is easy to pass one in the wrong \
                         position or leave one at a default nobody checked.",
                        block.span.line_start, program.path
                    ))
                    .remedy(format!(
                        "Look at what the callers actually pass. If most of them repeat the \
                         same handful of values, those belong in a wrapper macro rather than \
                         in every call to %{name}."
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
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "deeply nested programs"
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
                        "Logic in {} is nested {} levels deep",
                        program.path, metrics.max_nesting_depth
                    ))
                    .labelled(format!(
                        "{} — {} levels deep",
                        program.path, metrics.max_nesting_depth
                    ))
                    // The depth belongs on the row, not here: this card
                    // covers every deeply nested program and quoting one
                    // program's depth states it of all of them (D035).
                    .detail(format!(
                        "Past about {threshold} levels of nesting it is hard to say which \
                         records reach the bottom."
                    ))
                    .remedy(
                        "The usual fix is to leave early instead of nesting further: subset \
                         once at the top with a where or a delete, so the body only handles \
                         the records that matter.",
                    )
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

/// DUP002 — blocks with the same structure over different names.
///
/// DUP001 finds exact copies once literals are folded. This finds the other
/// half: the block someone copied and then renamed throughout. It is the more
/// common shape in clinical code, because copying a derivation and swapping
/// the variable names is how a second endpoint usually gets written.
///
/// Its own clone pass rather than the shared one, because folding identifiers
/// is far more aggressive and needs a much longer minimum run — at DUP001's
/// threshold every `data x; set y; run;` in the study matches every other.
pub struct NearDuplicateBlock;

impl Rule for NearDuplicateBlock {
    fn id(&self) -> RuleId {
        RuleId::new("DUP002")
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "blocks that are the same code over different names"
    }
    fn category(&self) -> FindingCategory {
        FindingCategory::Maintainability
    }
    fn default_severity(&self) -> Severity {
        Severity::Medium
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let min = context.thresholds.count("DUP002.min_tokens", 120) as usize;

        let units: Vec<klew_metrics::CloneUnit> = context
            .programs
            .iter()
            .map(|p| klew_metrics::CloneUnit {
                file: p.file,
                lexed: p.lexed,
            })
            .collect();

        // Exact clones are DUP001's finding. Reporting them twice under two
        // ids would double every duplication number in the report.
        let exact: BTreeSet<(u32, u32)> = context
            .clones
            .iter()
            .flat_map(|g| g.occurrences.iter())
            .map(|o| (o.span.file.0, o.span.line_start))
            .collect();

        klew_metrics::find_clones_with(&units, min, true)
            .into_iter()
            .filter(|group| {
                !group
                    .occurrences
                    .iter()
                    .all(|o| exact.contains(&(o.span.file.0, o.span.line_start)))
            })
            .filter_map(|group| {
                let first = group.occurrences.first()?;
                let lines: u32 = group
                    .occurrences
                    .iter()
                    .map(|o| o.span.line_end.saturating_sub(o.span.line_start) + 1)
                    .max()
                    .unwrap_or(0);

                let mut draft = DraftBuilder::at(
                    first.span,
                    Evidence::Duplication {
                        clone_group: group.id,
                        token_count: group.token_count,
                        occurrences: group.occurrences.len() as u32,
                    },
                )
                .title(format!(
                    "The same ~{lines} lines appear in {} places with different names",
                    group.occurrences.len()
                ))
                .labelled(format!(
                    "{}:{}",
                    context.file_path(first.span.file),
                    first.span.line_start
                ))
                .detail(
                    "Same structure, different variables. A copy that was renamed rather than \
                     parameterised: when the derivation changes, every copy has to change the \
                     same way, and the one that gets missed is where two outputs start to \
                     disagree.",
                )
                .remedy(
                    "Check whether the differences are really parameters. Where they are, one \
                     macro with arguments replaces the copies. Where the logic genuinely \
                     differs, leave it — a shared macro with a flag for every difference is \
                     worse than two honest copies.",
                );

                for occurrence in group.occurrences.iter().skip(1) {
                    draft = draft.also_at(occurrence.span);
                }
                Some(draft.build())
            })
            .collect()
    }
}
