use klew_lexer::{LexResult, Token, TokenKind};
use klew_model::{DiagnosticKind, FileId, ParseDiagnostic, SourceSpan};

use crate::block::{Block, BlockKind, MacroParam, Terminator};

/// Guards against a pathological file nesting macros without end. SAS itself
/// has no such depth in practice; this exists so a hostile file cannot grow the
/// stack without bound (`CONSTRAINTS.md` C4).
pub const MAX_NESTING_DEPTH: usize = 100;

#[derive(Debug, Clone)]
pub struct StructuralParse {
    /// Top-level blocks in source order. Steps inside a macro are that macro's
    /// children, not entries here.
    pub blocks: Vec<Block>,
    pub diagnostics: Vec<ParseDiagnostic>,
}

impl StructuralParse {
    /// Every block at every depth, parents before children.
    pub fn all_blocks(&self) -> Vec<&Block> {
        self.blocks.iter().flat_map(|b| b.walk()).collect()
    }
}

/// Finds block structure. Never fails: an unrecognised construct produces a
/// diagnostic and the scan continues from the next statement boundary.
pub fn parse_structure(file: FileId, lexed: &LexResult) -> StructuralParse {
    Parser {
        file,
        source: &lexed.source,
        tokens: &lexed.tokens,
        pos: 0,
        open: Vec::new(),
        finished: Vec::new(),
        diagnostics: Vec::new(),
    }
    .run()
}

/// A block that has been opened but not yet closed.
struct Open {
    kind: BlockKind,
    start_token: u32,
    children: Vec<Block>,
}

struct Parser<'a> {
    file: FileId,
    source: &'a str,
    tokens: &'a [Token],
    pos: usize,
    open: Vec<Open>,
    finished: Vec<Block>,
    diagnostics: Vec<ParseDiagnostic>,
}

impl<'a> Parser<'a> {
    fn run(mut self) -> StructuralParse {
        let mut at_statement_start = true;

        while self.pos < self.tokens.len() {
            let index = self.pos;
            let token = &self.tokens[index];

            if token.is_trivia() {
                self.pos += 1;
                continue;
            }

            // `%macro`/`%mend` belong to the macro preprocessor, which runs
            // before Base SAS is parsed and does not respect its statement
            // boundaries (CLAUDE.md: "two interleaved languages") — real code
            // nests a macro definition inside an in-progress statement (e.g.
            // generating a `merge` list), and it is not a boundary of that
            // statement. So these dispatch regardless of statement position;
            // `open_macro_def` itself decides, from `at_statement_start`,
            // whether an open step is genuinely being implicitly ended or is
            // just the parent this definition nests inside.
            let is_macro_boundary = token.kind == TokenKind::MacroCall
                && matches!(
                    token.text(self.source).to_ascii_lowercase().as_str(),
                    "%macro" | "%mend"
                );

            if at_statement_start || is_macro_boundary {
                self.dispatch(index, at_statement_start);
            }

            if self.pos == index {
                // Nothing was consumed: this token is part of the statement
                // body, and only a `;` ends it.
                at_statement_start = token.kind == TokenKind::Semicolon;
                self.pos += 1;
            } else {
                // A handler consumed through the statement's `;`, so whatever
                // comes next starts a statement.
                at_statement_start = true;
            }
        }

        self.close_all_at_eof();

        StructuralParse {
            blocks: self.finished,
            diagnostics: self.diagnostics,
        }
    }

    fn dispatch(&mut self, index: usize, at_statement_start: bool) {
        let token = &self.tokens[index];
        let text = token.text(self.source);

        match &token.kind {
            TokenKind::Word => match text.to_ascii_lowercase().as_str() {
                "data" => self.open_data_step(index),
                "proc" => self.open_proc_step(index),
                "run" => self.close_step(index, Terminator::Run),
                "quit" => self.close_step(index, Terminator::Quit),
                "libname" => self.single_statement(index, |name| BlockKind::Libname {
                    libref: name.unwrap_or_default(),
                }),
                "filename" => self.single_statement(index, |name| BlockKind::Filename {
                    fileref: name.unwrap_or_default(),
                }),
                _ => {}
            },
            TokenKind::MacroCall => match text.to_ascii_lowercase().as_str() {
                "%macro" => self.open_macro_def(index, at_statement_start),
                "%mend" => self.close_macro_def(index),
                "%include" => self.single_statement(index, |_| BlockKind::Include),
                "%let" => self.single_statement(index, |name| BlockKind::Let {
                    name: name.unwrap_or_default(),
                }),
                // Anything else in statement position is a call to a user
                // macro, which needs no semicolon.
                other if !crate::extract::is_macro_keyword(other) => {
                    self.skip_macro_invocation(index)
                }
                _ => {}
            },
            _ => {}
        }
    }

    // ------------------------------------------------------------- opening

    fn open_data_step(&mut self, index: usize) {
        self.close_open_step_implicitly(index);
        self.push_open(index, BlockKind::DataStep);
    }

    fn open_proc_step(&mut self, index: usize) {
        self.close_open_step_implicitly(index);
        let name = self
            .next_significant_after(index)
            .filter(|i| self.tokens[*i].kind == TokenKind::Word)
            .map(|i| self.tokens[i].text(self.source).to_ascii_uppercase())
            .unwrap_or_default();

        if name.is_empty() {
            self.diagnose(
                index,
                DiagnosticKind::UnknownConstruct,
                "`proc` is not followed by a procedure name".to_string(),
            );
        }
        self.push_open(index, BlockKind::ProcStep { name });
    }

    fn open_macro_def(&mut self, index: usize, at_statement_start: bool) {
        // Between statements, an open step really has been ended by this —
        // SAS itself has no construct that leaves one dangling there. Mid-
        // statement, the opposite is true: the macro layer runs first and
        // does not touch Base SAS statement boundaries, so a `%macro` nested
        // inside one (e.g. building a `merge` list) ends nothing; it just
        // becomes a nested block the enclosing step keeps scanning past.
        if at_statement_start {
            self.close_open_step_implicitly(index);
        }

        let name_index = self
            .next_significant_after(index)
            .filter(|i| self.tokens[*i].kind == TokenKind::Word);

        let name = match name_index {
            Some(i) => self.tokens[i].text(self.source).to_ascii_uppercase(),
            None => {
                self.diagnose(
                    index,
                    DiagnosticKind::UnknownConstruct,
                    "`%macro` is not followed by a macro name".to_string(),
                );
                String::new()
            }
        };

        let params = name_index.map(|i| self.parse_params(i)).unwrap_or_default();

        self.push_open(index, BlockKind::MacroDef { name, params });
    }

    /// `(a, b=, c=default)` — positional parameters have no `=`.
    /// Consumes a user macro invocation in statement position.
    ///
    /// SAS needs no semicolon after `%flag(inds=a, outds=b)` — the call ends
    /// at its closing parenthesis, or at the name when there is no argument
    /// list. Without consuming it the statement never ends, and every macro
    /// defined below is missed along with its dataset references and call
    /// edges (D030).
    ///
    /// Only reached in statement position and only for names that are not
    /// macro-language keywords: `%put Data is fine;` is a statement running
    /// to its semicolon, and ending it after `%put` would read `Data` as the
    /// start of a step that does not exist.
    fn skip_macro_invocation(&mut self, index: usize) {
        let open_paren = self
            .next_significant_after(index)
            .filter(|i| self.tokens[*i].text(self.source) == "(");

        let Some(open_paren) = open_paren else {
            // `%setup` with no arguments is still a complete call.
            self.pos = index + 1;
            return;
        };

        // A `)` inside a quoted argument is one token from the lexer, not a
        // Punct, so it cannot close the list by accident.
        let mut depth = 0usize;
        let mut i = open_paren;
        while i < self.tokens.len() {
            match self.tokens[i].text(self.source) {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        self.pos = i + 1;
                        return;
                    }
                }
                _ => {}
            }
            i += 1;
        }

        // Unbalanced. Consume the name only, so the caller keeps scanning
        // rather than treating the rest of the file as one statement.
        self.pos = index + 1;
    }

    fn parse_params(&mut self, after: usize) -> Vec<MacroParam> {
        let Some(open_paren) = self.next_significant_after(after) else {
            return Vec::new();
        };
        if self.tokens[open_paren].text(self.source) != "(" {
            return Vec::new();
        }

        let mut params = Vec::new();
        let mut current = String::new();
        let mut default: Option<String> = None;
        let mut depth = 0usize;
        let mut i = open_paren;

        while i < self.tokens.len() {
            let token = &self.tokens[i];
            let text = token.text(self.source);

            match text {
                "(" => {
                    depth += 1;
                    if depth > 1 {
                        push_text(&mut current, &mut default, text);
                    }
                }
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        finish_param(&mut params, &mut current, &mut default);
                        break;
                    }
                    push_text(&mut current, &mut default, text);
                }
                "," if depth == 1 => finish_param(&mut params, &mut current, &mut default),
                "=" if depth == 1 && default.is_none() => default = Some(String::new()),
                // Whitespace inside a default is meaningful — `sortby=usubjid
                // visit` is two by-variables, not one impossible name.
                _ if token.is_trivia() => push_text(&mut current, &mut default, " "),
                _ => push_text(&mut current, &mut default, text),
            }
            i += 1;
        }

        params
    }

    fn single_statement(&mut self, index: usize, make: impl Fn(Option<String>) -> BlockKind) {
        let name = self
            .next_significant_after(index)
            .filter(|i| {
                matches!(
                    self.tokens[*i].kind,
                    TokenKind::Word | TokenKind::NameLiteral { .. }
                )
            })
            .map(|i| self.tokens[i].text(self.source).to_ascii_uppercase());

        let end = self.find_statement_end(index);
        let block = self.build_block(make(name), index, end, Terminator::Semicolon, Vec::new());
        self.attach(block);
        self.pos = end + 1;
    }

    // ------------------------------------------------------------- closing

    fn close_step(&mut self, index: usize, terminator: Terminator) {
        let is_step = matches!(
            self.open.last().map(|o| &o.kind),
            Some(BlockKind::DataStep | BlockKind::ProcStep { .. })
        );

        if !is_step {
            // `run;` outside any step is harmless in SAS but tells us the
            // structure is not what we think it is, so say so rather than
            // silently discarding it.
            self.diagnose(
                index,
                DiagnosticKind::UnknownConstruct,
                format!(
                    "`{}` with no open step",
                    self.tokens[index].text(self.source).to_ascii_lowercase()
                ),
            );
            return;
        }

        let end = self.find_statement_end(index);
        self.pop_open(end, terminator);
        self.pos = end + 1;
    }

    fn close_macro_def(&mut self, index: usize) {
        self.close_open_step_implicitly_as(index, Terminator::ImplicitMacroEnd);

        if !matches!(
            self.open.last().map(|o| &o.kind),
            Some(BlockKind::MacroDef { .. })
        ) {
            self.diagnose(
                index,
                DiagnosticKind::UnknownConstruct,
                "`%mend` with no open macro definition".to_string(),
            );
            return;
        }

        let end = self.find_statement_end(index);
        self.pop_open(end, Terminator::Mend);
        self.pos = end + 1;
    }

    /// SAS closes an open step when the next step begins. This is normal code,
    /// not an error — but it is worth reporting, because a missing `run;` is
    /// also how a step ends up containing statements nobody intended.
    fn close_open_step_implicitly(&mut self, index: usize) {
        self.close_open_step_implicitly_as(index, Terminator::ImplicitNextStep);
    }

    fn close_open_step_implicitly_as(&mut self, index: usize, terminator: Terminator) {
        if !matches!(
            self.open.last().map(|o| &o.kind),
            Some(BlockKind::DataStep | BlockKind::ProcStep { .. })
        ) {
            return;
        }

        // End the block at its last real token, not at the whitespace before
        // the next statement — that run of blanks reaches into the next line
        // and would put the block's end on the wrong one.
        let end = self.last_significant_before(index);
        let label = self
            .open
            .last()
            .map(|o| block_label(&o.kind))
            .unwrap_or_default();

        self.pop_open(end, terminator);
        self.diagnose(
            index,
            DiagnosticKind::MissingStepTerminator,
            format!("{label} has no `run;`; closed by the following statement"),
        );
    }

    fn close_all_at_eof(&mut self) {
        // The last real token, not the trailing newline, so an unclosed block
        // ends on the last line that has code on it.
        let last = self.last_significant_before(self.tokens.len());

        while let Some(open) = self.open.last() {
            let label = block_label(&open.kind);
            let needs = match open.kind {
                BlockKind::MacroDef { .. } => "`%mend;`",
                _ => "`run;`",
            };
            self.diagnose_at_end(
                DiagnosticKind::MissingStepTerminator,
                format!("{label} is never closed by {needs}; the file ends first"),
            );
            self.pop_open(last, Terminator::EndOfFile);
        }
    }

    // ------------------------------------------------------------- helpers

    fn push_open(&mut self, start_token: usize, kind: BlockKind) {
        if self.open.len() >= MAX_NESTING_DEPTH {
            self.diagnose(
                start_token,
                DiagnosticKind::RecursionLimitReached,
                format!("nesting deeper than {MAX_NESTING_DEPTH} blocks; not descending further"),
            );
            return;
        }
        self.open.push(Open {
            kind,
            start_token: start_token as u32,
            children: Vec::new(),
        });
    }

    fn pop_open(&mut self, end_token: usize, terminator: Terminator) {
        let Some(open) = self.open.pop() else { return };
        let block = self.build_block(
            open.kind,
            open.start_token as usize,
            end_token,
            terminator,
            open.children,
        );
        self.attach(block);
    }

    fn attach(&mut self, block: Block) {
        match self.open.last_mut() {
            Some(parent) => parent.children.push(block),
            None => self.finished.push(block),
        }
    }

    fn build_block(
        &self,
        kind: BlockKind,
        start_token: usize,
        end_token: usize,
        terminator: Terminator,
        children: Vec<Block>,
    ) -> Block {
        let end_token = end_token
            .max(start_token)
            .min(self.tokens.len().saturating_sub(1));
        let start = self.tokens.get(start_token);
        let end = self.tokens.get(end_token);

        let span = match (start, end) {
            (Some(s), Some(e)) => SourceSpan {
                file: self.file,
                line_start: s.span.line_start,
                line_end: e.span.line_end,
                col_start: s.span.col_start,
                col_end: e.span.col_end,
            },
            _ => SourceSpan {
                file: self.file,
                line_start: 1,
                line_end: 1,
                col_start: 1,
                col_end: 1,
            },
        };

        Block {
            kind,
            span,
            tokens: start_token as u32..(end_token as u32 + 1),
            terminator,
            children,
        }
    }

    fn last_significant_before(&self, index: usize) -> usize {
        self.tokens
            .iter()
            .enumerate()
            .take(index)
            .filter(|(_, t)| !t.is_trivia())
            .map(|(i, _)| i)
            .next_back()
            .unwrap_or(index.saturating_sub(1))
    }

    fn next_significant_after(&self, index: usize) -> Option<usize> {
        self.tokens
            .iter()
            .enumerate()
            .skip(index + 1)
            .find(|(_, t)| !t.is_trivia())
            .map(|(i, _)| i)
    }

    /// Index of the `;` ending this statement, or the last token if the file
    /// ends first.
    fn find_statement_end(&self, from: usize) -> usize {
        self.tokens
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, t)| t.kind == TokenKind::Semicolon)
            .map(|(i, _)| i)
            .unwrap_or(self.tokens.len().saturating_sub(1))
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

    fn diagnose_at_end(&mut self, kind: DiagnosticKind, message: String) {
        let span = self.tokens.last().map(|t| t.span);
        self.diagnostics.push(ParseDiagnostic {
            file: self.file,
            span,
            kind,
            message,
        });
    }
}

fn block_label(kind: &BlockKind) -> String {
    match kind {
        BlockKind::MacroDef { name, .. } => format!("macro {name}"),
        BlockKind::DataStep => "data step".to_string(),
        BlockKind::ProcStep { name } => format!("proc {name}"),
        BlockKind::Include => "%include".to_string(),
        BlockKind::Let { name } => format!("%let {name}"),
        BlockKind::Libname { libref } => format!("libname {libref}"),
        BlockKind::Filename { fileref } => format!("filename {fileref}"),
    }
}

fn push_text(current: &mut String, default: &mut Option<String>, text: &str) {
    match default {
        Some(value) => value.push_str(text),
        None => current.push_str(text),
    }
}

fn finish_param(params: &mut Vec<MacroParam>, current: &mut String, default: &mut Option<String>) {
    let name = current.trim().to_ascii_uppercase();
    if !name.is_empty() {
        params.push(MacroParam {
            name,
            default: default.clone().map(|d| d.trim().to_string()),
        });
    }
    current.clear();
    *default = None;
}
