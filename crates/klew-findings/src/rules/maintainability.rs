//! Rules about code that will be hard to keep working.

use std::collections::{BTreeMap, BTreeSet};

use klew_lexer::TokenKind;
use klew_model::{EdgeKind, EntityKind, Evidence, FindingCategory, Resolution, RuleId, Severity};
use klew_sas::BlockKind;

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
    fn name(&self) -> &'static str {
        "Code copied word for word"
    }
    fn looks_for(&self) -> &'static str {
        "Blocks that appear in more than one place, where correcting one copy and not the others makes them disagree"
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
    fn name(&self) -> &'static str {
        "Shared code that nothing calls"
    }
    fn looks_for(&self) -> &'static str {
        "Macros defined here and never used, which may be finished with or may be called in a way Klew cannot see"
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
    fn name(&self) -> &'static str {
        "Datasets nothing reads"
    }
    fn looks_for(&self) -> &'static str {
        "Datasets created and never used again, which is normal for a final result and a question everywhere else"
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

/// HARD001 — the most common reason a study will not run elsewhere.
pub struct HardcodedPath;

impl Rule for HardcodedPath {
    fn id(&self) -> RuleId {
        RuleId::new("HARD001")
    }
    fn name(&self) -> &'static str {
        "File paths that only work on one computer"
    }
    fn looks_for(&self) -> &'static str {
        "Locations written into the code outside the setup files, which stop working when the study moves"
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
        Severity::High
    }

    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft> {
        let mut drafts = Vec::new();

        for program in &context.programs {
            // A hardcoded path in a setup program is the right answer, not a
            // defect. Something has to name the machine eventually, and doing
            // it in one place is the remedy this rule recommends everywhere
            // else — reporting it there punished studies for being correct.
            //
            // Only skipped where a setup folder is actually known. An empty
            // layout means Klew could not tell, and silently excusing every
            // program on that basis would turn an unrecognised structure into
            // a way to hide findings.
            if context.layout.is_in(program.path, klew_model::Area::Setup) {
                continue;
            }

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

/// HARD003 — a subject identifier written into the code.
///
/// Somebody finds one subject wrong the week before a data cut, patches it in
/// the derivation, and the patch ships. The next cut has that subject's value
/// forced whatever the raw data now says, and nothing in the output shows it —
/// the table is one row different from the database and no log line mentions
/// it.
///
/// Deliberately narrow, because the last rule in this family was not. HARD002
/// reported hardcoded *thresholds* and was removed for its false-positive rate
/// (D036): "any literal in derivation logic" cannot be made quiet. A subject
/// identifier is different — there is no legitimate reason for one to appear
/// in a study's code at all.
pub struct HardcodedSubject;

impl Rule for HardcodedSubject {
    fn id(&self) -> RuleId {
        RuleId::new("HARD003")
    }
    fn name(&self) -> &'static str {
        "A subject written into the code"
    }
    fn looks_for(&self) -> &'static str {
        "A subject identifier compared against in the code, which is how a one-off fix for one patient ends up applying to every run after it"
    }
    fn aggregation(&self) -> crate::rule::Aggregation {
        crate::rule::Aggregation::PerRule
    }
    fn thing(&self) -> &'static str {
        "subjects named in the code"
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
            for found in crate::rules::statements::hardcoded_subjects(program) {
                if context.is_ignored("HARD003", &found.subject) {
                    continue;
                }
                drafts.push(
                    DraftBuilder::at(
                        found.at,
                        Evidence::HardcodedPath {
                            path: found.subject.clone(),
                        },
                    )
                    .title(format!("The code names subject {}", found.subject))
                    .labelled(format!(
                        "{} = \"{}\" at {}",
                        found.variable.to_lowercase(),
                        found.subject,
                        context.file_path(found.at.file)
                    ))
                    .detail(
                        "A subject named in the code is almost always a fix for one patient \
                         that was never taken out. It applies to every run after it, whatever \
                         the raw data says by then, and nothing in the output shows that one \
                         row was treated differently from the rest.",
                    )
                    .remedy(
                        "Find out what was wrong with this subject and whether it is still \
                         wrong. If the data was fixed at source, delete the line. If it cannot \
                         be, the correction belongs in a documented exception dataset the \
                         program reads, where somebody reviewing the study can see it.",
                    )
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
pub struct ExcessiveParameters;

impl Rule for ExcessiveParameters {
    fn id(&self) -> RuleId {
        RuleId::new("MAINT001")
    }
    fn name(&self) -> &'static str {
        "Shared code with too many settings"
    }
    fn looks_for(&self) -> &'static str {
        "Macros taking more options than anyone can hold in mind, where a call is easy to get wrong"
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
    fn name(&self) -> &'static str {
        "Logic nested too deeply to follow"
    }
    fn looks_for(&self) -> &'static str {
        "Programs where conditions sit inside conditions far enough that a reader loses track of what applies when"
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
        Severity::Medium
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
    fn name(&self) -> &'static str {
        "Code copied and then changed"
    }
    fn looks_for(&self) -> &'static str {
        "Blocks with the same shape over different names, where the copies have already started to drift apart"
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
