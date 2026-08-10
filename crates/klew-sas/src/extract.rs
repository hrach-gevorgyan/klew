//! Pass 2: facts from blocks.
//!
//! The rule that shapes all of this (`TESTING.md`): **it is always better to
//! emit a diagnostic than to quietly skip.** A missed dataset reference is
//! worse than a crash, because the resulting lineage graph looks authoritative
//! and is wrong. Every construct this pass declines to interpret says so.

use std::collections::{HashMap, HashSet};

use klew_lexer::{LexResult, Token, TokenKind};
use klew_model::{
    DiagnosticKind, FileId, OutputKind, ParseDiagnostic, Resolution, SourceSpan, StepContext,
    StepKind, UnresolvableReason,
};

use crate::{
    block::{Block, BlockKind},
    facts::{DatasetRef, Fact, ParsedFile},
    outputs::ExtractConfig,
    project::{include_closures, SourceFile},
    structure::StructuralParse,
    symbols::{normalize_dataset, SymbolTable},
};

/// Statements that name input datasets in a data step.
const INPUT_STATEMENTS: &[&str] = &["set", "merge", "update", "modify"];

/// Options that carry a dataset name, across procs. Extracted even for a proc
/// Klew does not know, because `data=`/`out=` are near-universal and losing
/// them silently would be a lineage hole.
const INPUT_OPTIONS: &[&str] = &["data", "base", "compare", "cntlin", "inds"];
const OUTPUT_OPTIONS: &[&str] = &["out", "outdata", "cntlout", "outtable"];

/// Procs whose options Klew understands (`SAS-PARSING.md`). Anything else gets
/// its `data=`/`out=` read and a diagnostic saying the rest was not understood.
const KNOWN_PROCS: &[&str] = &[
    "SORT",
    "FREQ",
    "MEANS",
    "SUMMARY",
    "TRANSPOSE",
    "SQL",
    "REPORT",
    "PRINT",
    "DATASETS",
    "FORMAT",
    "COMPARE",
    "TABULATE",
    "UNIVARIATE",
    "APPEND",
    "CONTENTS",
    "EXPORT",
    "IMPORT",
    "PRINTTO",
];

/// Parses one file in isolation. Convenient for tests and for a single-file
/// check; a real project should use [`parse_project`], because a program that
/// includes a macro library cannot be understood without it.
pub fn parse_file(file: FileId, lexed: &LexResult) -> ParsedFile {
    let source = SourceFile {
        file,
        path: "",
        lexed,
    };
    parse_project(&[source])
        .pop()
        .unwrap_or_else(|| ParsedFile {
            file,
            blocks: Vec::new(),
            facts: Vec::new(),
            diagnostics: Vec::new(),
        })
}

/// Parses every file in a project, resolving `%include` so a program is
/// analysed with the macros it actually has in scope.
///
/// Returns one `ParsedFile` per input, in the same order. Facts from an
/// included macro body belong to the including program — it is what causes the
/// write — while their spans stay in the file the code lives in.
pub fn parse_project(files: &[SourceFile]) -> Vec<ParsedFile> {
    parse_project_with(files, &ExtractConfig::default())
}

/// As [`parse_project`], with the study's own conventions — currently the
/// output macros that produce its deliverables.
pub fn parse_project_with(files: &[SourceFile], config: &ExtractConfig) -> Vec<ParsedFile> {
    let structures: HashMap<FileId, StructuralParse> = files
        .iter()
        .map(|source| {
            (
                source.file,
                crate::structure::parse_structure(source.file, source.lexed),
            )
        })
        .collect();

    let closures = include_closures(files, &structures);

    let contexts: HashMap<FileId, FileContext> = files
        .iter()
        .map(|source| {
            (
                source.file,
                FileContext {
                    source: &source.lexed.source,
                    tokens: &source.lexed.tokens,
                },
            )
        })
        .collect();

    // A macro called anywhere in the project is bound at those call sites. One
    // called nowhere is walked once with its parameters unbound, because it may
    // still be called from outside the project.
    let called_anywhere: HashSet<String> = files
        .iter()
        .flat_map(|source| {
            source
                .lexed
                .tokens
                .iter()
                .filter(|token| token.kind == TokenKind::MacroCall)
                .map(|token| {
                    token
                        .text(&source.lexed.source)
                        .trim_start_matches('%')
                        .to_ascii_uppercase()
                })
        })
        .collect();

    files
        .iter()
        .map(|source| {
            let structure =
                structures
                    .get(&source.file)
                    .cloned()
                    .unwrap_or_else(|| StructuralParse {
                        blocks: Vec::new(),
                        diagnostics: Vec::new(),
                    });

            // In scope: this file's macros, plus everything it includes.
            let mut definitions = HashMap::new();
            for included in closures.get(&source.file).into_iter().flatten() {
                if let Some(other) = structures.get(included) {
                    for block in &other.blocks {
                        register_definitions(block, &mut definitions);
                    }
                }
            }
            for block in &structure.blocks {
                register_definitions(block, &mut definitions);
            }

            extract_with_scope(
                source.file,
                &source.lexed.diagnostics,
                structure,
                &contexts,
                definitions,
                &called_anywhere,
                config,
            )
        })
        .collect()
}

/// Records every macro definition in a block tree, at any depth.
fn register_definitions(block: &Block, into: &mut HashMap<String, Block>) {
    if let BlockKind::MacroDef { name, .. } = &block.kind {
        into.insert(name.clone(), block.clone());
    }
    for child in &block.children {
        register_definitions(child, into);
    }
}

/// One file's text and tokens. The extractor swaps between these as it follows
/// a macro call into the file that defines it.
#[derive(Debug, Clone, Copy)]
struct FileContext<'a> {
    source: &'a str,
    tokens: &'a [Token],
}

fn extract_with_scope(
    file: FileId,
    lex_diagnostics: &[ParseDiagnostic],
    structure: StructuralParse,
    contexts: &HashMap<FileId, FileContext>,
    definitions: HashMap<String, Block>,
    called_anywhere: &HashSet<String>,
    config: &ExtractConfig,
) -> ParsedFile {
    let Some(own) = contexts.get(&file).copied() else {
        return ParsedFile {
            file,
            blocks: structure.blocks,
            facts: Vec::new(),
            diagnostics: structure.diagnostics,
        };
    };

    let mut extractor = Extractor {
        file,
        source: own.source,
        tokens: own.tokens,
        contexts,
        symbols: SymbolTable::new(),
        facts: Vec::new(),
        // The lexer's diagnostics come first: an unterminated string or a
        // Latin-1 fallback is evidence about how much of the file was read at
        // all, and dropping it here left RISK005 unable to fire on the one
        // thing it exists to report.
        diagnostics: lex_diagnostics
            .iter()
            .cloned()
            .chain(structure.diagnostics.iter().cloned())
            .collect(),
        definitions,
        expanding: Vec::new(),
        expansions: 0,
        config,
    };

    extractor.walk(0..own.tokens.len() as u32, &structure.blocks, None);

    // Macros defined in this file that nothing anywhere calls still contribute
    // lineage — walked once unbound, which yields PartiallyResolved names
    // rather than nothing at all.
    let mut uncalled: Vec<Block> = extractor
        .definitions
        .values()
        .filter(|block| match &block.kind {
            BlockKind::MacroDef { name, .. } => {
                block.span.file == file && !called_anywhere.contains(name)
            }
            _ => false,
        })
        .cloned()
        .collect();

    // Source order, not `HashMap` order. Without this the uncalled macros are
    // walked in whatever order the hash gives, so their facts — and every
    // finding derived from them — come out in a different order on each run.
    //
    // It survived until a fixture had enough uncalled macros to make a
    // collision likely: with two, two runs usually agree by chance; with
    // sixteen they never do. A report that changes between runs over
    // unchanged code cannot be audit evidence and breaks `--compare`, which
    // reads reordering as findings appearing and disappearing.
    uncalled.sort_by_key(|block| (block.span.line_start, block.tokens.start));

    for block in uncalled {
        extractor.expand_body(&block, None);
    }

    ParsedFile {
        file,
        blocks: structure.blocks,
        facts: extractor.facts,
        diagnostics: extractor.diagnostics,
    }
}

/// Backstop against a macro that calls itself through a chain Klew cannot see
/// through. Real code never approaches this.
const MAX_EXPANSIONS: usize = 500;

struct Extractor<'a> {
    /// The file whose tokens are currently being read. Changes while walking
    /// a macro body that lives in an included file, so every span stays in
    /// the file its code is actually in.
    file: FileId,
    source: &'a str,
    tokens: &'a [Token],
    contexts: &'a HashMap<FileId, FileContext<'a>>,
    symbols: SymbolTable,
    facts: Vec<Fact>,
    diagnostics: Vec<ParseDiagnostic>,
    /// Macro definitions found in this file, by uppercased name.
    definitions: HashMap<String, Block>,
    /// Names currently being expanded, so recursion terminates.
    expanding: Vec<String>,
    expansions: usize,
    /// The study's own conventions — which macros produce deliverables.
    config: &'a ExtractConfig,
}

impl<'a> Extractor<'a> {
    fn visit(&mut self, block: &Block, parent: Option<&StepContext>) {
        match &block.kind {
            BlockKind::MacroDef { name, params } => {
                // The definition itself yields one fact. Its body is walked at
                // each call site instead, so the parameters carry the values
                // the caller actually passed.
                self.facts.push(Fact::DefinesMacro {
                    name: name.clone(),
                    params: params.clone(),
                    at: block.span,
                });
                for child in &block.children {
                    if matches!(child.kind, BlockKind::MacroDef { .. }) {
                        self.visit(child, None);
                    }
                }
            }

            BlockKind::DataStep => {
                let context = StepContext {
                    step_kind: StepKind::DataStep,
                    step_span: block.span,
                    // The macro this step was reached through. Built fresh
                    // here, which is what used to lose the enclosing
                    // MacroBody context entirely.
                    via_macro: self.expanding.last().cloned(),
                };
                self.extract_data_step(block, &context);
                for child in &block.children {
                    self.visit(child, Some(&context));
                }
            }

            BlockKind::ProcStep { name } => {
                let context = StepContext {
                    step_kind: StepKind::Proc(name.clone()),
                    step_span: block.span,
                    via_macro: self.expanding.last().cloned(),
                };
                self.extract_proc_step(block, name, &context);
                for child in &block.children {
                    self.visit(child, Some(&context));
                }
            }

            BlockKind::Let { name } => self.extract_let(block, name),
            BlockKind::Include => self.extract_include(block),
            BlockKind::Libname { libref } => self.extract_libname(block, libref),
            BlockKind::Filename { .. } => {}
        }

        let _ = parent;
    }

    /// Walks a token range in source order, visiting child blocks where they
    /// occur and treating everything between them as loose statements.
    ///
    /// Order is not cosmetic here. `%let lib = qc;` between two steps changes
    /// what the second one reads, so visiting all blocks first and statements
    /// afterwards resolves half the file against the wrong values — and does
    /// it silently.
    fn walk(
        &mut self,
        range: std::ops::Range<u32>,
        children: &[Block],
        context: Option<&StepContext>,
    ) {
        let end = (range.end as usize).min(self.tokens.len());
        let mut cursor = range.start as usize;

        for child in children {
            let child_start = child.tokens.start as usize;
            if child_start >= end {
                break;
            }
            if cursor < child_start {
                self.scan_statements_in(cursor..child_start, context);
            }
            self.visit(child, context);
            cursor = (child.tokens.end as usize).max(cursor);
        }

        if cursor < end {
            self.scan_statements_in(cursor..end, context);
        }
    }

    // ------------------------------------------------------ macro binding

    /// Walks a macro body with its parameters bound to what this call site
    /// passed. `args` is `None` for a macro nothing in this file calls, whose
    /// parameters are then unbound and whose names come out
    /// `PartiallyResolved`.
    fn expand_body(&mut self, definition: &Block, args: Option<&CallArgs>) {
        let BlockKind::MacroDef { name, params } = &definition.kind else {
            return;
        };

        if self.expanding.iter().any(|n| n == name) {
            self.diagnose(
                definition.tokens.start as usize,
                DiagnosticKind::RecursionLimitReached,
                format!("macro {name} calls itself; the body was walked once, not repeatedly"),
            );
            return;
        }
        if self.expansions >= MAX_EXPANSIONS {
            self.diagnose(
                definition.tokens.start as usize,
                DiagnosticKind::RecursionLimitReached,
                format!("more than {MAX_EXPANSIONS} macro call sites analysed; stopping"),
            );
            return;
        }
        // The definition may live in an included file. Read its tokens from
        // that file while walking it, so every span points at the code as
        // written rather than at wherever the call happened to be.
        let definition_file = definition.span.file;
        let previous = (self.file, self.source, self.tokens);
        if definition_file != self.file {
            let Some(context) = self.contexts.get(&definition_file).copied() else {
                self.diagnose(
                    definition.tokens.start as usize,
                    DiagnosticKind::UnknownConstruct,
                    format!("macro {name} is defined in a file that was not provided"),
                );
                return;
            };
            self.file = definition_file;
            self.source = context.source;
            self.tokens = context.tokens;
        }

        self.expansions += 1;
        self.expanding.push(name.clone());
        self.symbols.enter_macro();

        for (index, param) in params.iter().enumerate() {
            match args.and_then(|a| a.value_for(param, index)) {
                Some(raw) => {
                    let resolved = self.symbols.resolve_text(&raw, definition.span);
                    self.symbols
                        .bind_param(&param.name, resolved.text, resolved.resolution);
                }
                None => {
                    self.symbols.declare_param(
                        &param.name,
                        param.default.as_deref(),
                        definition.span,
                    );
                }
            }
        }

        let context = StepContext {
            step_kind: StepKind::MacroBody,
            step_span: definition.span,
            via_macro: Some(name.clone()),
        };
        self.walk(
            definition.tokens.clone(),
            &definition.children,
            Some(&context),
        );

        self.symbols.leave_macro();
        self.expanding.pop();
        (self.file, self.source, self.tokens) = previous;
    }

    /// `%name(a, b=1, c=x y)` — positional arguments in order, keyword
    /// arguments by name.
    fn parse_call_args(&self, after: usize, to: usize) -> Option<CallArgs> {
        let open = self.next_significant(after, to)?;
        if self.text_at(open) != "(" {
            return None;
        }

        let mut args = CallArgs::default();
        let mut current = String::new();
        let mut key: Option<String> = None;
        let mut depth = 0usize;
        let mut i = open;

        while i < to && i < self.tokens.len() {
            let token = &self.tokens[i];
            let text = token.text(self.source);

            match text {
                "(" => {
                    depth += 1;
                    if depth > 1 {
                        current.push_str(text);
                    }
                }
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        args.push(key.take(), &current);
                        break;
                    }
                    current.push_str(text);
                }
                "," if depth == 1 => {
                    args.push(key.take(), &current);
                    current.clear();
                }
                "=" if depth == 1 && key.is_none() => {
                    key = Some(current.trim().to_string());
                    current.clear();
                }
                _ if token.is_trivia() => current.push(' '),
                _ => current.push_str(text),
            }
            i += 1;
        }

        Some(args)
    }

    // ---------------------------------------------------------- data steps

    fn extract_data_step(&mut self, block: &Block, context: &StepContext) {
        let mut i = block.tokens.start as usize;
        let end = (block.tokens.end as usize).min(self.tokens.len());
        let mut first_statement = true;

        while i < end {
            let Some(statement_start) = self.next_significant(i, end) else {
                break;
            };
            let statement_end = self.statement_end(statement_start, end);
            let keyword = self.word_at(statement_start).to_ascii_lowercase();

            if first_statement && keyword == "data" {
                self.extract_data_statement(statement_start + 1, statement_end, context);
                first_statement = false;
            } else if INPUT_STATEMENTS.contains(&keyword.as_str()) {
                self.extract_names(statement_start + 1, statement_end, context, Direction::Read);
                // `modify` rewrites the dataset it reads; the data statement
                // already recorded the write, so only the read is new here.
            } else {
                self.scan_statement_for_side_effects(statement_start, statement_end, context);
            }

            i = statement_end + 1;
        }
    }

    /// `data a b(keep=x) _null_ / view=v;`
    fn extract_data_statement(&mut self, from: usize, to: usize, context: &StepContext) {
        let mut i = from;
        while i < to {
            let Some(start) = self.next_significant(i, to) else {
                break;
            };
            let text = self.text_at(start);

            // `/ view=x` and `/ pgm=x` describe the step, not another output.
            if text == "/" {
                break;
            }

            let Some((name, next)) = self.read_name(start, to) else {
                i = start + 1;
                continue;
            };

            if name.eq_ignore_ascii_case("_null_") {
                // Writes nothing. Recording WORK._NULL_ would invent a dataset
                // that every _null_ step in the project appears to share.
                i = self.skip_options(next, to);
                continue;
            }

            let reference = self.make_ref(&name, self.span_of(start));
            self.push_dataset(Direction::Write, reference, self.span_of(start), context);
            i = self.skip_options(next, to);
        }
    }

    fn extract_names(&mut self, from: usize, to: usize, context: &StepContext, dir: Direction) {
        let mut i = from;
        let mut found = false;

        while i < to {
            let Some(start) = self.next_significant(i, to) else {
                break;
            };
            let text = self.text_at(start);

            // `end=`, `indsname=`, `in=` name variables, not datasets.
            if text.eq_ignore_ascii_case("end")
                || text.eq_ignore_ascii_case("indsname")
                || text.eq_ignore_ascii_case("nobs")
                || text.eq_ignore_ascii_case("point")
                || text.eq_ignore_ascii_case("key")
            {
                i = self.skip_assignment(start, to);
                continue;
            }

            let Some((name, next)) = self.read_name(start, to) else {
                i = start + 1;
                continue;
            };

            let reference = self.make_ref(&name, self.span_of(start));
            self.push_dataset(dir, reference, self.span_of(start), context);
            found = true;
            i = self.skip_options(next, to);
        }

        if !found {
            // A `set;` with no name reads _LAST_. Klew does not track creation
            // order, so it must say so rather than record nothing.
            self.diagnose(
                from.saturating_sub(1),
                DiagnosticKind::UnknownConstruct,
                "statement names no dataset; it reads _LAST_, which Klew does not track"
                    .to_string(),
            );
        }
    }

    // --------------------------------------------------------- proc steps

    fn extract_proc_step(&mut self, block: &Block, proc_name: &str, context: &StepContext) {
        if proc_name.eq_ignore_ascii_case("SQL") {
            self.extract_sql(block, context);
            return;
        }

        if !KNOWN_PROCS.contains(&proc_name) {
            self.diagnose(
                block.tokens.start as usize,
                DiagnosticKind::UnknownConstruct,
                format!(
                    "PROC {proc_name} is not in the known-options table; \
                     only data=/out= were read"
                ),
            );
        }

        let start = block.tokens.start as usize;
        let end = (block.tokens.end as usize).min(self.tokens.len());
        let mut i = start;
        let mut named_an_input = false;

        while i < end {
            let Some(statement_start) = self.next_significant(i, end) else {
                break;
            };
            let statement_end = self.statement_end(statement_start, end);

            if self.extract_options(statement_start, statement_end, context, proc_name) {
                named_an_input = true;
            }
            self.extract_ods_output(statement_start, statement_end, context);
            self.extract_ods_destination(statement_start, statement_end);

            if proc_name == "EXPORT" {
                self.extract_export_outfile(statement_start, statement_end);
            }
            if proc_name == "DATASETS" {
                self.diagnose_datasets_statement(statement_start, statement_end);
            }
            if proc_name == "FORMAT" {
                self.extract_format_definition(statement_start, statement_end);
            }

            self.scan_statement_for_side_effects(statement_start, statement_end, context);
            i = statement_end + 1;
        }

        // `proc sort;` with no data= sorts _LAST_.
        if !named_an_input && needs_an_input(proc_name) {
            self.diagnose(
                start,
                DiagnosticKind::UnknownConstruct,
                format!(
                    "PROC {proc_name} names no input dataset; it uses _LAST_, \
                     which Klew does not track"
                ),
            );
        }
    }

    /// Reads every `option=dataset` pair in a statement. Returns whether an
    /// input option was seen.
    fn extract_options(
        &mut self,
        from: usize,
        to: usize,
        context: &StepContext,
        proc_name: &str,
    ) -> bool {
        let mut i = from;
        let mut saw_input = false;

        while i < to {
            let Some(index) = self.next_significant(i, to) else {
                break;
            };
            let word = self.word_at(index).to_ascii_lowercase();

            // PROC DATASETS names libraries here, not datasets: `library=`,
            // and `in=`/`out=` on a copy statement are librefs. Its members
            // are named in statements, which diagnose_datasets_statement
            // reports.
            if proc_name == "DATASETS" {
                i = index + 1;
                continue;
            }

            // PROC APPEND inverts the usual direction: base= is what gets
            // written, data= is what gets read.
            let (is_input, is_output) = if proc_name == "APPEND" && word == "base" {
                (false, true)
            } else {
                (
                    INPUT_OPTIONS.contains(&word.as_str()),
                    OUTPUT_OPTIONS.contains(&word.as_str()),
                )
            };

            if !is_input && !is_output {
                i = index + 1;
                continue;
            }

            let Some(equals) = self.next_significant(index + 1, to) else {
                break;
            };
            if self.text_at(equals) != "=" {
                i = index + 1;
                continue;
            }
            let Some(value_start) = self.next_significant(equals + 1, to) else {
                break;
            };

            if self.text_at(value_start).eq_ignore_ascii_case("_last_") {
                self.diagnose(
                    value_start,
                    DiagnosticKind::UnknownConstruct,
                    "`_LAST_` names whichever dataset was created most recently; \
                     Klew does not track creation order"
                        .to_string(),
                );
                i = value_start + 1;
                continue;
            }

            let Some((name, next)) = self.read_name(value_start, to) else {
                i = value_start + 1;
                continue;
            };

            let reference = self.make_ref(&name, self.span_of(value_start));
            let direction = if is_input {
                saw_input = true;
                Direction::Read
            } else {
                Direction::Write
            };
            self.push_dataset(direction, reference, self.span_of(value_start), context);
            i = self.skip_options(next, to);
        }

        saw_input
    }

    /// `ods rtf file="output/t_ae.rtf";` — a deliverable leaving SAS.
    ///
    /// Only a destination with a `file=` (or `body=`) counts. `ods rtf close;`
    /// names the destination and writes nothing, and counting it would double
    /// every output in the study.
    fn extract_ods_destination(&mut self, from: usize, to: usize) {
        if !self.word_at(from).eq_ignore_ascii_case("ods") {
            return;
        }
        let Some(second) = self.next_significant(from + 1, to) else {
            return;
        };
        let destination = self.word_at(second).to_string();

        // `ods graphics / imagename="f_15_02_lsmean" imagefmt=png;` — how
        // every figure in every study is produced. It is not a file
        // destination: the file lands in whatever `ods listing gpath=` points
        // at, and `listing` is deliberately excluded from the destination list
        // because counting it would double every output. So the graphics
        // statement is read on its own, and without this no figure in any
        // study was ever a deliverable.
        if destination.eq_ignore_ascii_case("graphics") {
            self.extract_ods_graphics(second, to);
            return;
        }

        if !crate::outputs::is_file_destination(&destination) {
            return;
        }

        // `file=` is the usual spelling; `body=` is the HTML-family equivalent.
        let mut i = second + 1;
        while i < to {
            let Some(key) = self.next_significant(i, to) else {
                break;
            };
            let word = self.word_at(key).to_ascii_lowercase();
            let Some(equals) = self.next_significant(key + 1, to) else {
                break;
            };
            if self.text_at(equals) != "=" || (word != "file" && word != "body") {
                i = key + 1;
                continue;
            }
            let Some(value) = self.next_significant(equals + 1, to) else {
                break;
            };

            let raw = self.text_at(value).to_string();
            let span = self.span_of(value);
            self.push_output(&raw, OutputKind::from_hint(&destination), span);
            return;
        }
    }

    /// `ods graphics / imagename="f_15_02_lsmean" imagefmt=png;`
    ///
    /// The figure half of a TLF package. `imagename` is the file's stem and
    /// `imagefmt` its extension; the folder comes from `ods listing gpath=`,
    /// which is not read here because deliverables are matched on the stem.
    ///
    /// `ods graphics on;` and `ods graphics / reset width=9in;` name nothing
    /// and produce nothing — counting those would invent a deliverable in
    /// every program that draws anything.
    fn extract_ods_graphics(&mut self, from: usize, to: usize) {
        let mut name: Option<(String, klew_model::SourceSpan)> = None;
        let mut format = String::new();

        let mut i = from;
        while i < to {
            let Some(key) = self.next_significant(i, to) else {
                break;
            };
            let word = self.word_at(key).to_ascii_lowercase();
            let Some(equals) = self.next_significant(key + 1, to) else {
                break;
            };
            if self.text_at(equals) != "=" {
                i = key + 1;
                continue;
            }
            let Some(value) = self.next_significant(equals + 1, to) else {
                break;
            };

            match word.as_str() {
                "imagename" => {
                    name = Some((self.text_at(value).to_string(), self.span_of(value)));
                }
                "imagefmt" => {
                    format = self.text_at(value).trim_matches(['"', '\'']).to_string();
                }
                _ => {}
            }
            i = value + 1;
        }

        let Some((raw, span)) = name else {
            return;
        };
        // The quotes come off so the extension can be appended, and go back on
        // so the name is stored the way every other output is.
        let stem = raw.trim_matches(['"', '\'']);
        if stem.is_empty() {
            return;
        }
        let format = if format.is_empty() {
            "png".to_string()
        } else {
            format
        };
        let file = format!("\"{stem}.{format}\"");

        self.push_output(&file, OutputKind::from_hint(&format), span);
    }

    /// `proc export data=adam.adsl outfile="transfer/adsl.csv" dbms=csv;`
    fn extract_export_outfile(&mut self, from: usize, to: usize) {
        let mut i = from;
        while i < to {
            let Some(key) = self.next_significant(i, to) else {
                break;
            };
            if !self.word_at(key).eq_ignore_ascii_case("outfile") {
                i = key + 1;
                continue;
            }
            let Some(equals) = self.next_significant(key + 1, to) else {
                break;
            };
            if self.text_at(equals) != "=" {
                i = key + 1;
                continue;
            }
            let Some(value) = self.next_significant(equals + 1, to) else {
                break;
            };

            let raw = self.text_at(value).to_string();
            let span = self.span_of(value);
            let hint = crate::outputs::normalize_output(&raw);
            self.push_output(&raw, OutputKind::from_hint(&hint), span);
            return;
        }
    }

    /// Records a deliverable, resolving `&name` references as far as they go.
    ///
    /// An unresolvable name is still recorded. The deliverable exists either
    /// way, and dropping it because Klew cannot name it is exactly the silent
    /// omission the project forbids.
    fn push_output(&mut self, raw: &str, kind: OutputKind, at: SourceSpan) {
        let resolved = self.symbols.resolve_text(raw, at);

        for name in crate::symbols::reference_names(raw) {
            let resolution = self
                .symbols
                .resolve_text(&format!("&{name}"), at)
                .resolution;
            self.facts.push(Fact::UsesMacroVar {
                name: name.to_ascii_uppercase(),
                at,
                resolution,
            });
        }

        if let Resolution::Unresolvable { raw_text, reason } = &resolved.resolution {
            self.diagnostics.push(ParseDiagnostic {
                file: self.file,
                span: Some(at),
                kind: DiagnosticKind::UnknownConstruct,
                message: format!(
                    "output file `{raw_text}` cannot be resolved statically ({reason:?})"
                ),
            });
        }

        // Mirrors `make_ref`. When only part of the path resolved, the useful
        // answer is what *did*: in `"&outpath.\&file..rtf"` with `&file` bound
        // at the call site but `&outpath` set in a file Klew was not given, the
        // deliverable is still `T_AE_SUMMARY.RTF`. Using the raw text instead
        // would name every table in the study `&FILE..RTF` and collapse them
        // into one node.
        let name = match &resolved.resolution {
            Resolution::Literal | Resolution::ResolvedMacroVar { .. } => {
                crate::outputs::normalize_output(&resolved.text)
            }
            Resolution::PartiallyResolved { .. } => {
                crate::outputs::normalize_output(&resolved.known_part)
            }
            Resolution::Unresolvable { .. } => crate::outputs::normalize_output(raw),
        };
        // The stem must carry something a person would recognise. If every
        // identifying part of the name was a macro variable Klew could not
        // resolve, all that survives is punctuation and an extension — and a
        // node called `.RTF`, shared by every table in the study, is worse than
        // no node at all. Declining is reported, never silent (C4).
        let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(&name);
        if !stem.chars().any(|c| c.is_ascii_alphanumeric()) {
            self.diagnostics.push(ParseDiagnostic {
                file: self.file,
                span: Some(at),
                kind: DiagnosticKind::UnknownConstruct,
                message: format!(
                    "an output file is written here, but its name `{raw}` is built \
                     entirely from macro variables Klew could not resolve, so the \
                     deliverable could not be identified"
                ),
            });
            return;
        }
        self.facts.push(Fact::ProducesOutput {
            name,
            raw: raw.to_string(),
            kind,
            at,
            resolution: resolved.resolution,
        });
    }

    /// `%export_rtf(ds=work.ae_table, file=t_ae_summary);` — a study's own
    /// wrapper. Only fires for macros named in `klew.toml`, and only on a
    /// named argument: guessing by position would attach the wrong name to a
    /// real deliverable.
    fn extract_output_macro(&mut self, call: usize, name: &str) {
        let Some(pattern) = self.config.output_macro(name).cloned() else {
            return;
        };
        let Some(open) = self.next_significant(call + 1, self.tokens.len()) else {
            return;
        };
        if self.text_at(open) != "(" {
            return;
        }

        let mut depth = 0usize;
        let mut i = open;
        while i < self.tokens.len() {
            match self.text_at(i) {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {
                    if depth == 1 && self.word_at(i).eq_ignore_ascii_case(&pattern.file_param) {
                        if let Some(equals) = self.next_significant(i + 1, self.tokens.len()) {
                            if self.text_at(equals) == "=" {
                                if let Some(value) =
                                    self.next_significant(equals + 1, self.tokens.len())
                                {
                                    let raw = self.text_at(value).to_string();
                                    let span = self.span_of(value);
                                    self.push_output(&raw, pattern.kind, span);
                                    return;
                                }
                            }
                        }
                    }
                }
            }
            i += 1;
        }
    }

    /// `ods output survivalplot=work.km_plot_data;`
    fn extract_ods_output(&mut self, from: usize, to: usize, context: &StepContext) {
        if !self.word_at(from).eq_ignore_ascii_case("ods") {
            return;
        }
        let Some(second) = self.next_significant(from + 1, to) else {
            return;
        };
        if !self.word_at(second).eq_ignore_ascii_case("output") {
            return;
        }

        let mut i = second + 1;
        while i < to {
            let Some(index) = self.next_significant(i, to) else {
                break;
            };
            let Some(equals) = self.next_significant(index + 1, to) else {
                break;
            };
            if self.text_at(equals) != "=" {
                i = index + 1;
                continue;
            }
            let Some(value_start) = self.next_significant(equals + 1, to) else {
                break;
            };
            if let Some((name, next)) = self.read_name(value_start, to) {
                let reference = self.make_ref(&name, self.span_of(value_start));
                self.push_dataset(
                    Direction::Write,
                    reference,
                    self.span_of(value_start),
                    context,
                );
                i = next;
                continue;
            }
            i = value_start + 1;
        }
    }

    /// `value $sexf ...` / `invalue` / `picture` — a format catalog entry. A
    /// program that later applies `$sexf.` depends on whatever defined it.
    fn extract_format_definition(&mut self, from: usize, to: usize) {
        let keyword = self.word_at(from).to_ascii_lowercase();
        if !matches!(keyword.as_str(), "value" | "invalue" | "picture") {
            return;
        }
        let Some(name_index) = self.next_significant(from + 1, to) else {
            return;
        };

        // `$sexf` lexes as a `$` punctuation token then a word; a numeric
        // format is just the word.
        let (name, span_index) = if self.text_at(name_index) == "$" {
            match self.next_significant(name_index + 1, to) {
                Some(word) => (format!("${}", self.text_at(word)), word),
                None => return,
            }
        } else {
            (self.text_at(name_index).to_string(), name_index)
        };

        if name.is_empty() || name == "$" {
            return;
        }
        // Each mapping is one `=`. Counted over the statement rather than
        // parsed, because the left-hand side of a format value can be a
        // literal, a range, a list or `other`, and none of that changes how
        // many values the entry has.
        let value_count = (span_index..to).filter(|i| self.text_at(*i) == "=").count() as u32;

        // The value list itself, so FMT001 can tell a format defined twice
        // from a format defined twice *differently*. Significant tokens only,
        // uppercased: the same entry rewrapped or recased is the same entry,
        // and reporting it as a disagreement is how the rule came to fire on
        // every shared format catalogue that was included from two places.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for index in (span_index + 1)..to {
            let text = self.text_at(index);
            if text.trim().is_empty() {
                continue;
            }
            std::hash::Hash::hash(&text.to_ascii_uppercase(), &mut hasher);
        }
        let content = std::hash::Hasher::finish(&hasher);

        self.facts.push(Fact::DefinesFormat {
            name: name.to_ascii_uppercase(),
            value_count,
            content,
            at: self.span_of(span_index),
        });
    }

    /// `format sex $sexf. age 3.;` — every user-defined format applied here.
    ///
    /// A format reference is a word followed by `.`, optionally `$`-prefixed
    /// and optionally carrying a width (`$racecd8.`). Built-in names are
    /// dropped: a study applies dozens of them and none is a dependency
    /// anybody has to manage.
    fn extract_format_uses(&mut self, from: usize, to: usize) {
        if !self.word_at(from).eq_ignore_ascii_case("format") {
            return;
        }

        let mut index = from + 1;
        while index < to {
            if self.text_at(index) != "." {
                index += 1;
                continue;
            }

            // Walk back over the width digits to the name itself.
            let Some(word) = self.previous_significant(index, from) else {
                index += 1;
                continue;
            };
            let raw = self.text_at(word).to_string();
            let name = raw
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .to_string();
            if name.is_empty() {
                index += 1;
                continue;
            }

            let dollar = self
                .previous_significant(word, from)
                .is_some_and(|i| self.text_at(i) == "$");
            let full = if dollar {
                format!("${name}")
            } else {
                name.clone()
            };

            if !is_builtin_format(&full) {
                self.facts.push(Fact::UsesFormat {
                    name: full.to_ascii_uppercase(),
                    at: self.span_of(word),
                });
            }
            index += 1;
        }
    }

    /// PROC DATASETS names members in statements, not options. Until those are
    /// modelled, every one of them must be reported rather than vanish.
    fn diagnose_datasets_statement(&mut self, from: usize, to: usize) {
        let keyword = self.word_at(from).to_ascii_lowercase();
        if !matches!(
            keyword.as_str(),
            "delete" | "change" | "copy" | "select" | "modify" | "append" | "exchange"
        ) {
            return;
        }
        let text = self.statement_text(from, to);
        self.diagnose(
            from,
            DiagnosticKind::UnknownConstruct,
            format!(
                "PROC DATASETS `{keyword}` names members Klew does not yet model: {}",
                text.trim()
            ),
        );
    }

    // --------------------------------------------------------------- SQL

    /// A light sub-scan, not a SQL parser (`SAS-PARSING.md`). Every `from` and
    /// `join` source at any depth is a read; `create table`, `insert into`,
    /// `update` and `delete from` name writes.
    fn extract_sql(&mut self, block: &Block, context: &StepContext) {
        let start = block.tokens.start as usize;
        let end = (block.tokens.end as usize).min(self.tokens.len());
        let mut i = start;
        let mut in_passthrough = false;

        while i < end {
            let Some(index) = self.next_significant(i, end) else {
                break;
            };
            let word = self.word_at(index).to_ascii_lowercase();

            match word.as_str() {
                "connect" => {
                    in_passthrough = true;
                    self.diagnose(
                        index,
                        DiagnosticKind::UnknownConstruct,
                        "pass-through SQL: the tables named inside are not SAS datasets \
                         and are not followed"
                            .to_string(),
                    );
                    i = index + 1;
                }
                "disconnect" => {
                    // `disconnect from edc` — the word after `from` is the
                    // connection alias, not a dataset.
                    in_passthrough = false;
                    i = self.statement_end(index, end) + 1;
                }
                "create" => {
                    // `create table X as` / `create view X as`
                    let after = self.next_significant(index + 1, end);
                    let kind = after.map(|a| self.word_at(a).to_ascii_lowercase());
                    match kind.as_deref() {
                        Some("table") | Some("view") => {
                            let Some(name_start) =
                                self.next_significant(after.unwrap_or(index) + 1, end)
                            else {
                                i = index + 1;
                                continue;
                            };
                            if let Some((name, next)) = self.read_name(name_start, end) {
                                let reference = self.make_ref(&name, self.span_of(name_start));
                                self.push_dataset(
                                    Direction::Write,
                                    reference,
                                    self.span_of(name_start),
                                    context,
                                );
                                i = next;
                                continue;
                            }
                            i = name_start + 1;
                        }
                        _ => i = index + 1,
                    }
                }
                "from" | "join" if !in_passthrough => {
                    let Some(name_start) = self.next_significant(index + 1, end) else {
                        i = index + 1;
                        continue;
                    };
                    // `from (select ...)` is a subquery; its own `from` is
                    // picked up by the same loop.
                    if self.text_at(name_start) == "(" {
                        i = name_start + 1;
                        continue;
                    }
                    if self.word_at(name_start).eq_ignore_ascii_case("connection") {
                        i = name_start + 1;
                        continue;
                    }
                    if let Some((name, next)) = self.read_name(name_start, end) {
                        let reference = self.make_ref(&name, self.span_of(name_start));
                        self.push_dataset(
                            Direction::Read,
                            reference,
                            self.span_of(name_start),
                            context,
                        );
                        i = next;
                        continue;
                    }
                    i = name_start + 1;
                }
                "insert" | "update" | "delete" if !in_passthrough => {
                    // `insert into X`, `delete from X`, `update X`
                    let mut name_index = self.next_significant(index + 1, end);
                    if let Some(candidate) = name_index {
                        let next_word = self.word_at(candidate).to_ascii_lowercase();
                        if next_word == "into" || next_word == "from" {
                            name_index = self.next_significant(candidate + 1, end);
                        }
                    }
                    let Some(name_start) = name_index else {
                        i = index + 1;
                        continue;
                    };
                    if let Some((name, next)) = self.read_name(name_start, end) {
                        let reference = self.make_ref(&name, self.span_of(name_start));
                        // delete and update read the table as well as write it;
                        // recording only the write invents a dataset that is
                        // written and never read.
                        if word != "insert" {
                            self.push_dataset(
                                Direction::Read,
                                reference.clone(),
                                self.span_of(name_start),
                                context,
                            );
                        }
                        self.push_dataset(
                            Direction::Write,
                            reference,
                            self.span_of(name_start),
                            context,
                        );
                        i = next;
                        continue;
                    }
                    i = name_start + 1;
                }
                _ => i = index + 1,
            }
        }
    }

    // ------------------------------------------------- statement-level bits

    /// Constructs that matter wherever they appear: runtime code generation,
    /// `call symput`, and macro calls.
    fn scan_statement_for_side_effects(&mut self, from: usize, to: usize, _context: &StepContext) {
        // A `format` statement is legal in a data step and in most procs, so
        // it is picked up here rather than only under PROC FORMAT.
        self.extract_format_uses(from, to);

        let mut i = from;
        while i <= to && i < self.tokens.len() {
            let token = &self.tokens[i];
            if token.is_trivia() {
                i += 1;
                continue;
            }
            let text = token.text(self.source);

            if text.eq_ignore_ascii_case("execute") || text.eq_ignore_ascii_case("dosubl") {
                let preceded_by_call = self
                    .previous_significant(i, from)
                    .map(|p| self.word_at(p).eq_ignore_ascii_case("call"))
                    .unwrap_or(false);
                if preceded_by_call || text.eq_ignore_ascii_case("dosubl") {
                    self.diagnose(
                        i,
                        DiagnosticKind::UnknownConstruct,
                        "code generated at run time; the datasets it touches cannot be \
                         known from the source"
                            .to_string(),
                    );
                }
            }

            if text.eq_ignore_ascii_case("symput") || text.eq_ignore_ascii_case("symputx") {
                self.extract_symput(i, to);
            }

            if token.kind == TokenKind::MacroCall && !is_macro_keyword(text) {
                let name = text.trim_start_matches('%').to_ascii_uppercase();
                let span = token.span;
                self.facts.push(Fact::CallsMacro {
                    name: name.clone(),
                    at: span,
                });

                // A configured wrapper such as `%export_rtf(file=t_ae)` is how
                // most studies actually produce a deliverable.
                self.extract_output_macro(i, &name);

                // Walk the body here, with this call's arguments bound. A macro
                // Klew cannot see — autocall, a compiled catalog, another file
                // — yields the call fact and nothing more, which is the honest
                // answer rather than a guess.
                if let Some(definition) = self.definitions.get(&name).cloned() {
                    let args = self.parse_call_args(i + 1, to);
                    self.expand_body(&definition, args.as_ref());
                }
            }

            // `&var` resolves inside double quotes and stays literal inside
            // single ones (SAS-PARSING.md). The lexer records which; ignoring
            // the double-quoted case makes every `title "Study &studyid"`
            // look like the variable was never used.
            if let TokenKind::Str {
                quote: klew_lexer::Quote::Double,
                ..
            } = token.kind
            {
                for name in crate::symbols::reference_names(text) {
                    let raw = format!("&{name}");
                    let resolution = self.symbols.resolve_text(&raw, token.span).resolution;
                    self.facts.push(Fact::UsesMacroVar {
                        name: name.to_ascii_uppercase(),
                        at: token.span,
                        resolution,
                    });
                }
            }

            if let TokenKind::MacroVarRef { .. } = token.kind {
                let raw = text.to_string();
                let name = raw
                    .trim_start_matches('&')
                    .trim_end_matches('.')
                    .to_ascii_uppercase();
                let resolution = self.symbols.resolve_text(&raw, token.span).resolution;
                self.facts.push(Fact::UsesMacroVar {
                    name,
                    at: token.span,
                    resolution,
                });
            }

            i += 1;
        }
    }

    /// `call symputx("target", ...)` — the variable exists but its value comes
    /// from data.
    fn extract_symput(&mut self, index: usize, to: usize) {
        let Some(open) = self.next_significant(index + 1, to) else {
            return;
        };
        let Some(first_arg) = self.next_significant(open + 1, to) else {
            return;
        };
        let text = self.text_at(first_arg);
        let name = text.trim_matches(|c| c == '"' || c == '\'').to_string();
        if name.is_empty() {
            return;
        }
        self.symbols
            .assign_from_data(&name, UnresolvableReason::CallSymput);
        self.facts.push(Fact::AssignsMacroVar {
            name: name.to_ascii_uppercase(),
            at: self.span_of(first_arg),
            resolution: Resolution::Unresolvable {
                raw_text: name,
                reason: UnresolvableReason::CallSymput,
            },
        });
    }

    fn extract_let(&mut self, block: &Block, name: &str) {
        let start = block.tokens.start as usize;
        let end = (block.tokens.end as usize).min(self.tokens.len());

        let value = self
            .next_significant(start + 1, end)
            .and_then(|n| self.next_significant(n + 1, end))
            .map(|equals| self.statement_text(equals + 1, end))
            .unwrap_or_default();
        let value = value.trim().trim_end_matches(';').trim().to_string();

        let resolution = self.symbols.assign(name, &value, block.span, false);
        self.facts.push(Fact::AssignsMacroVar {
            name: name.to_string(),
            at: block.span,
            resolution,
        });
    }

    fn extract_include(&mut self, block: &Block) {
        let start = block.tokens.start as usize;
        let end = (block.tokens.end as usize).min(self.tokens.len());
        let raw = self
            .next_significant(start + 1, end)
            .map(|i| self.text_at(i).to_string())
            .unwrap_or_default();
        let target = raw.trim_matches(|c| c == '"' || c == '\'').to_string();
        let resolved = self.symbols.resolve_text(&target, block.span);

        self.facts.push(Fact::Includes {
            target: resolved.text,
            raw,
            at: block.span,
            resolution: resolved.resolution,
        });
    }

    fn extract_libname(&mut self, block: &Block, libref: &str) {
        let start = block.tokens.start as usize;
        let end = (block.tokens.end as usize).min(self.tokens.len());
        let rest = self
            .next_significant(start + 1, end)
            .map(|i| self.statement_text(i + 1, end))
            .unwrap_or_default();
        let path = rest.trim().trim_end_matches(';').trim().to_string();

        // `libname x clear;` and `libname x list;` name the libref but assign
        // it nowhere — CLEAR deassigns it, LIST only prints what it already
        // points at. Recording either as an assignment invents a library
        // pointed at the path "clear", and a macro that opens and closes a
        // transport libref once per domain (every %include-per-domain
        // pattern in this codebase's own transfer/ programs does exactly
        // that) counted every close as a second, phantom assignment —
        // "assigned 64 times" for a libref genuinely assigned 32. Same shape
        // as `ods rtf close;` not being a second deliverable, just one
        // statement later than that fix reached.
        if path.eq_ignore_ascii_case("clear") || path.eq_ignore_ascii_case("list") {
            return;
        }

        let resolved = self.symbols.resolve_text(&path, block.span);

        self.facts.push(Fact::AssignsLibref {
            libref: libref.to_string(),
            path: resolved.text,
            at: block.span,
            resolution: resolved.resolution,
        });
    }

    /// Statements that are not blocks: `%local`, bare macro calls, `%if`.
    fn scan_statements_in(&mut self, range: std::ops::Range<usize>, context: Option<&StepContext>) {
        let default_context = StepContext {
            step_kind: StepKind::MacroBody,
            step_span: self.span_of(range.start),
            via_macro: self.expanding.last().cloned(),
        };
        let context = context.cloned().unwrap_or(default_context);

        let mut i = range.start;
        let end = range.end.min(self.tokens.len());

        while i < end {
            let Some(statement_start) = self.next_significant(i, end) else {
                break;
            };
            let statement_end = self.statement_end(statement_start, end);
            let keyword = self.text_at(statement_start).to_ascii_lowercase();

            match keyword.as_str() {
                "%local" => {
                    let mut j = statement_start + 1;
                    while let Some(index) = self.next_significant(j, statement_end) {
                        let name = self.text_at(index).to_string();
                        self.symbols.declare_local(&name);
                        j = index + 1;
                    }
                }
                // `%if cond %then %let x = ...;` — the assignment may simply
                // not happen, which is a different kind of unknown from a
                // value that was never written down.
                "%if" | "%else" => self.extract_conditional_let(statement_start, statement_end),
                // `ods rtf file="…";` normally sits between steps rather than
                // inside one, so the deliverable is found here.
                "ods" => self.extract_ods_destination(statement_start, statement_end),
                _ => {}
            }

            self.scan_statement_for_side_effects(statement_start, statement_end, &context);
            i = statement_end + 1;
        }
    }

    fn extract_conditional_let(&mut self, from: usize, to: usize) {
        let mut i = from;
        while i < to {
            if !self.text_at(i).eq_ignore_ascii_case("%let") {
                i += 1;
                continue;
            }
            let Some(name_index) = self.next_significant(i + 1, to) else {
                return;
            };
            let name = self.text_at(name_index).to_string();
            let Some(equals) = self.next_significant(name_index + 1, to) else {
                return;
            };
            let value = self.statement_text(equals + 1, to).trim().to_string();
            let span = self.span_of(name_index);

            let resolution = self.symbols.assign(&name, &value, span, true);
            self.facts.push(Fact::AssignsMacroVar {
                name: name.to_ascii_uppercase(),
                at: span,
                resolution,
            });
            i = to;
        }
    }

    // ------------------------------------------------------------ helpers

    fn push_dataset(
        &mut self,
        direction: Direction,
        dataset: DatasetRef,
        at: SourceSpan,
        context: &StepContext,
    ) {
        // A macro variable used to build a dataset name is used. Dataset names
        // are read by extract_names and extract_data_statement rather than by
        // the statement scanner, so without this every `data &outds;` looks
        // like the variable was assigned and never referenced.
        for name in crate::symbols::reference_names(&dataset.raw) {
            let resolution = self
                .symbols
                .resolve_text(&format!("&{name}"), at)
                .resolution;
            self.facts.push(Fact::UsesMacroVar {
                name: name.to_ascii_uppercase(),
                at,
                resolution,
            });
        }

        // An unresolvable reference is a high-severity finding, not a silent
        // omission — record the fact AND say why it cannot be verified.
        if let Resolution::Unresolvable { raw_text, reason } = &dataset.resolution {
            self.diagnostics.push(ParseDiagnostic {
                file: self.file,
                span: Some(at),
                kind: DiagnosticKind::UnknownConstruct,
                message: format!(
                    "dataset reference `{raw_text}` cannot be resolved statically ({reason:?})"
                ),
            });
        }

        let fact = match direction {
            Direction::Read => Fact::Reads {
                dataset,
                at,
                context: context.clone(),
            },
            Direction::Write => Fact::Writes {
                dataset,
                at,
                context: context.clone(),
            },
        };
        self.facts.push(fact);
    }

    fn make_ref(&self, raw: &str, at: SourceSpan) -> DatasetRef {
        let resolved = self.symbols.resolve_text(raw, at);
        let known = resolved.known_part.trim_matches('.').to_string();

        let name = match &resolved.resolution {
            Resolution::Literal | Resolution::ResolvedMacroVar { .. } => {
                normalize_dataset(&resolved.text)
            }
            Resolution::PartiallyResolved { .. } => normalize_dataset(&known),
            // Not normalized into WORK: when the name is unknown the library is
            // unknown too, and claiming WORK would be a guess dressed as a fact.
            Resolution::Unresolvable { .. } => raw.trim().to_ascii_uppercase(),
        };

        DatasetRef {
            name,
            raw: raw.to_string(),
            resolution: resolved.resolution,
        }
    }

    /// Reads a dataset name — `lib.member`, with macro references and name
    /// literals — returning it and the index just past it.
    fn read_name(&self, from: usize, to: usize) -> Option<(String, usize)> {
        let mut i = from;
        let mut text = String::new();

        while i < to && i < self.tokens.len() {
            let token = &self.tokens[i];
            let piece = token.text(self.source);

            let acceptable = matches!(
                token.kind,
                TokenKind::Word | TokenKind::MacroVarRef { .. } | TokenKind::NameLiteral { .. }
            ) || piece == ".";

            if !acceptable {
                break;
            }

            // `'Site Enrollment'n` is an identifier: the quotes and the `n` are
            // syntax, not part of the name.
            if matches!(token.kind, TokenKind::NameLiteral { .. }) {
                let inner = piece
                    .trim_end_matches(['n', 'N'])
                    .trim_matches(|c| c == '"' || c == '\'');
                text.push_str(inner);
            } else {
                text.push_str(piece);
            }
            i += 1;
        }

        if text.is_empty() || text == "." {
            return None;
        }
        Some((text, i))
    }

    /// Skips a `(...)` dataset option group if one follows.
    fn skip_options(&self, from: usize, to: usize) -> usize {
        let Some(index) = self.next_significant(from, to) else {
            return from;
        };
        if self.text_at(index) != "(" {
            return from;
        }

        let mut depth = 0usize;
        let mut i = index;
        while i < to && i < self.tokens.len() {
            match self.text_at(i) {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        i
    }

    /// Skips `name=value`, used where the name is a variable rather than a
    /// dataset.
    fn skip_assignment(&self, from: usize, to: usize) -> usize {
        match self.next_significant(from + 1, to) {
            Some(equals) if self.text_at(equals) == "=" => self
                .next_significant(equals + 1, to)
                .map(|v| v + 1)
                .unwrap_or(equals + 1),
            _ => from + 1,
        }
    }

    fn next_significant(&self, from: usize, to: usize) -> Option<usize> {
        (from..to.min(self.tokens.len())).find(|i| !self.tokens[*i].is_trivia())
    }

    fn previous_significant(&self, from: usize, floor: usize) -> Option<usize> {
        (floor..from).rev().find(|i| !self.tokens[*i].is_trivia())
    }

    /// Exclusive upper bound of the statement starting at `from`: the index of
    /// its `;`, or the end of the range when the file stops first.
    ///
    /// Returning `to - 1` here dropped the last token of any statement that
    /// never terminates, so a file cut off mid-name read `adam.` instead of
    /// `adam.ads` — a silently truncated dataset name in exactly the files
    /// least able to afford one.
    fn statement_end(&self, from: usize, to: usize) -> usize {
        let end = to.min(self.tokens.len());
        (from..end)
            .find(|i| self.tokens[*i].kind == TokenKind::Semicolon)
            .unwrap_or(end)
    }

    fn statement_text(&self, from: usize, to: usize) -> String {
        (from..to.min(self.tokens.len()))
            .map(|i| self.tokens[i].text(self.source))
            .collect()
    }

    fn text_at(&self, index: usize) -> &str {
        self.tokens
            .get(index)
            .map(|t| t.text(self.source))
            .unwrap_or_default()
    }

    fn word_at(&self, index: usize) -> &str {
        match self.tokens.get(index) {
            Some(t) if t.kind == TokenKind::Word || t.kind == TokenKind::MacroCall => {
                t.text(self.source)
            }
            _ => "",
        }
    }

    fn span_of(&self, index: usize) -> SourceSpan {
        self.tokens
            .get(index)
            .map(|t| t.span)
            .unwrap_or(SourceSpan {
                file: self.file,
                line_start: 1,
                line_end: 1,
                col_start: 1,
                col_end: 1,
            })
    }

    fn diagnose(&mut self, index: usize, kind: DiagnosticKind, message: String) {
        let span = self.tokens.get(index).map(|t| t.span);
        self.diagnostics.push(ParseDiagnostic {
            file: self.file,
            span,
            kind,
            message,
        });
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Read,
    Write,
}

/// Procs that operate on a dataset and will fall back to `_LAST_` if none is
/// named.
fn needs_an_input(proc_name: &str) -> bool {
    matches!(
        proc_name,
        "SORT" | "FREQ" | "MEANS" | "SUMMARY" | "PRINT" | "TRANSPOSE" | "REPORT" | "UNIVARIATE"
    )
}

/// Macro language, not project entities. `%length(&x)` is a call to the macro
/// processor, and recording it as a call to a user macro puts a node named
/// LENGTH in every graph with fan-in across the whole study — noise that
/// crowds out the real single-points-of-failure.
pub(crate) fn is_macro_keyword(text: &str) -> bool {
    matches!(
        text.to_ascii_lowercase().as_str(),
        // statements
        "%macro"
            | "%mend"
            | "%let"
            | "%if"
            | "%then"
            | "%else"
            | "%do"
            | "%end"
            | "%local"
            | "%global"
            | "%put"
            | "%return"
            | "%to"
            | "%by"
            | "%while"
            | "%until"
            | "%include"
            | "%abort"
            | "%goto"
            | "%window"
            | "%display"
            | "%syscall"
            | "%sysexec"
            // functions
            | "%eval"
            | "%sysevalf"
            | "%length"
            | "%index"
            | "%scan"
            | "%qscan"
            | "%substr"
            | "%qsubstr"
            | "%upcase"
            | "%qupcase"
            | "%lowcase"
            | "%qlowcase"
            | "%cmpres"
            | "%qcmpres"
            | "%trim"
            | "%qtrim"
            | "%left"
            | "%verify"
            | "%datatyp"
            | "%sysfunc"
            | "%qsysfunc"
            | "%sysget"
            | "%symexist"
            | "%symglobl"
            | "%symlocal"
            | "%sysmexecname"
            | "%sysprod"
            | "%str"
            | "%nrstr"
            | "%quote"
            | "%nrquote"
            | "%bquote"
            | "%nrbquote"
            | "%superq"
            | "%unquote"
    )
}

/// Arguments at one macro call site.
#[derive(Debug, Default)]
struct CallArgs {
    positional: Vec<String>,
    keyword: Vec<(String, String)>,
}

impl CallArgs {
    fn push(&mut self, key: Option<String>, value: &str) {
        let value = value.trim().to_string();
        match key {
            Some(key) if !key.is_empty() => self.keyword.push((key.to_ascii_uppercase(), value)),
            _ => {
                if !value.is_empty() {
                    self.positional.push(value);
                }
            }
        }
    }

    /// A keyword argument wins; otherwise positional arguments fill the
    /// positional parameters in order.
    fn value_for(&self, param: &crate::block::MacroParam, index: usize) -> Option<String> {
        if let Some((_, value)) = self
            .keyword
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(&param.name))
        {
            return Some(value.clone());
        }
        if param.default.is_none() {
            return self.positional.get(index).cloned();
        }
        None
    }
}

/// SAS's own formats, which are not a dependency anyone manages.
///
/// Deliberately generous rather than exhaustive: a built-in wrongly treated as
/// user-defined produces a false finding, while a user format wrongly treated
/// as built-in produces a missing one. Neither is good, but the first fires on
/// every study and would get the whole check switched off — and the names here
/// are the ones that actually appear in clinical code.
///
/// Anything matching `w.d` — a bare numeric like `8.2` — never reaches this
/// function, because it has no leading word.
fn is_builtin_format(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let bare = lower.trim_start_matches('$');

    matches!(
        bare,
        // Character
        "char" | "quote" | "upcase" | "hex" | "binary" | "octal" | "varying" | "ascii" | "ebcdic"
        // Numeric
        | "best" | "comma" | "commax" | "dollar" | "dollarx" | "e" | "float" | "frac"
        | "percent" | "percentn" | "negparen" | "words" | "wordf" | "z" | "ssn" | "zd"
        // Date and time
        | "date" | "datetime" | "day" | "ddmmyy" | "ddmmyyx" | "downame" | "dtdate"
        | "dtmonyy" | "dtyear" | "hhmm" | "hour" | "julian" | "juldate" | "mmddyy"
        | "mmddyyx" | "mmyy" | "monname" | "month" | "monyy" | "nldate" | "nltime"
        | "qtr" | "time" | "timeampm" | "tod" | "weekdate" | "weekday" | "worddate"
        | "year" | "yymmdd" | "yymmddx" | "yymm" | "yymon" | "yyq" | "yyqr"
    ) || bare.starts_with("nl")
        || is_iso_8601(bare)
        || is_dated_with_separator(bare)
}

/// `B8601DA`, `E8601DT`, `IS8601DZ` and the rest of the family.
///
/// What every SDTM `--DTC` variable is written with, and the gap that had
/// FMT002 reporting eight built-ins out of ten on one ordinary program. Each
/// prefix carries a dozen suffixes — `DA`, `DT`, `DN`, `TM`, `DZ`, `LZ` and
/// more — so this matches the shape rather than enumerating them, which is how
/// the gap happened the first time. The `8601` is four digits and cannot
/// collide with a study format name.
fn is_iso_8601(bare: &str) -> bool {
    let rest = bare
        .strip_prefix("is")
        .or_else(|| bare.strip_prefix('b'))
        .or_else(|| bare.strip_prefix('e'));

    rest.is_some_and(|rest| rest.starts_with("8601"))
}

/// `YYMMDDN`, `MMDDYYD`, `DDMMYYP` — the trailing letter picks the separator.
///
/// Only `x` was recognised, which is arbitrary: `b`, `c`, `d`, `n`, `p` and `s`
/// are the same format with a different character between the parts, and none
/// of them makes it user-defined.
fn is_dated_with_separator(bare: &str) -> bool {
    let Some(stem) = bare.get(..6) else {
        return false;
    };
    if !matches!(stem, "yymmdd" | "mmddyy" | "ddmmyy") {
        return false;
    }
    matches!(
        bare.get(6..),
        Some("")
            | Some("b")
            | Some("c")
            | Some("d")
            | Some("n")
            | Some("p")
            | Some("s")
            | Some("x")
    )
}
