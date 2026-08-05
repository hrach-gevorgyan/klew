use klew_model::{DiagnosticKind, FileId, ParseDiagnostic, SourceSpan};

use crate::{
    token::{Encoding, Quote, Token, TokenKind},
    LexResult, MAX_TOKENS,
};

/// Macro functions whose argument is quoted text. Their contents are held as
/// one opaque token: a `;` inside does not end a statement, and an `&` inside
/// may not be a reference at all.
const QUOTING_FUNCTIONS: &[&str] = &[
    "str", "nrstr", "quote", "nrquote", "bquote", "nrbquote", "superq", "unquote",
];

#[derive(Clone, Copy, PartialEq)]
enum DatalinesKind {
    /// `datalines;` / `cards;` — ends at a line holding only `;`.
    Single,
    /// `datalines4;` / `cards4;` — ends at a line holding only `;;;;`, so a
    /// data line may itself be a semicolon.
    Quad,
}

pub fn scan(file: FileId, source: String, encoding: Encoding) -> LexResult {
    let mut scanner = Scanner {
        file,
        bytes: source.as_bytes(),
        line_starts: line_starts(source.as_bytes()),
        pos: 0,
        tokens: Vec::new(),
        diagnostics: Vec::new(),
        at_statement_start: true,
        pending_datalines: None,
        truncated: false,
    };
    scanner.run();

    let (tokens, diagnostics, truncated) = (scanner.tokens, scanner.diagnostics, scanner.truncated);

    LexResult {
        source,
        tokens,
        diagnostics,
        encoding,
        truncated,
    }
}

fn line_starts(bytes: &[u8]) -> Vec<u32> {
    let mut starts = vec![0u32];
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            starts.push(i as u32 + 1);
        }
    }
    starts
}

struct Scanner<'a> {
    file: FileId,
    bytes: &'a [u8],
    line_starts: Vec<u32>,
    pos: usize,
    tokens: Vec<Token>,
    diagnostics: Vec<ParseDiagnostic>,
    /// True where a `*` begins a comment rather than multiplying. Set at the
    /// start of the file and after every `;`.
    at_statement_start: bool,
    pending_datalines: Option<DatalinesKind>,
    truncated: bool,
}

impl<'a> Scanner<'a> {
    fn run(&mut self) {
        while self.pos < self.bytes.len() {
            if self.tokens.len() >= MAX_TOKENS {
                self.truncated = true;
                self.diagnose(
                    None,
                    DiagnosticKind::TokenLimitReached,
                    format!("stopped after {MAX_TOKENS} tokens; the rest of the file was not read"),
                );
                return;
            }

            let before = self.pos;
            self.scan_one();

            // Every branch must consume at least one byte. If one ever fails to,
            // take the byte as Unknown rather than spinning forever — a hang on
            // a customer's file is as bad as a crash and harder to diagnose.
            if self.pos == before {
                self.pos = before + 1;
                self.push(before, TokenKind::Unknown);
            }
        }
    }

    fn scan_one(&mut self) {
        let start = self.pos;
        let Some(b) = self.byte(start) else { return };

        match b {
            // A UTF-8 byte order mark at the very start of the file. Windows
            // SAS editors write one routinely, and without this it fell to the
            // `Unknown` arm below, which clears `at_statement_start` — so a
            // `%macro` on line 1 stopped being a definition and the macro was
            // reported as called-but-never-defined. It is emitted as trivia
            // rather than skipped, because tokens must still tile the source.
            0xEF if start == 0 && self.byte(1) == Some(0xBB) && self.byte(2) == Some(0xBF) => {
                self.pos = start + 3;
                self.push(start, TokenKind::Whitespace);
            }
            b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c => self.scan_whitespace(start),
            b'/' if self.byte(start + 1) == Some(b'*') => self.scan_block_comment(start),
            b'*' if self.at_statement_start => self.scan_to_semicolon(
                start,
                2, // `*` alone; the `;` is part of the comment
                |terminated| TokenKind::StatementComment { terminated },
            ),
            b'%' if self.byte(start + 1) == Some(b'*') => {
                self.scan_to_semicolon(start, 3, |terminated| TokenKind::MacroComment {
                    terminated,
                })
            }
            b'%' if is_ident_start(self.byte(start + 1)) => self.scan_macro_word(start),
            b'&' if is_ident_start(self.byte(start + 1).filter(|c| *c != b'&'))
                || self.byte(start + 1) == Some(b'&') =>
            {
                self.scan_macro_var_ref(start)
            }
            b'\'' | b'"' => self.scan_quoted(start, b),
            b'0'..=b'9' => self.scan_number(start),
            _ if is_ident_start(Some(b)) => self.scan_word(start),
            b';' => self.scan_semicolon(start),
            _ if is_punct(b) => {
                self.pos = start + 1;
                self.at_statement_start = false;
                self.push(start, TokenKind::Punct);
            }
            _ => {
                self.pos = start + 1;
                self.at_statement_start = false;
                self.push(start, TokenKind::Unknown);
            }
        }
    }

    fn scan_whitespace(&mut self, start: usize) {
        self.pos = start;
        while matches!(
            self.byte(self.pos),
            Some(b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c)
        ) {
            self.pos += 1;
        }
        self.push(start, TokenKind::Whitespace);
    }

    /// SAS block comments do **not** nest: the first `*/` closes it. A lexer
    /// that nests them swallows whatever follows, silently.
    fn scan_block_comment(&mut self, start: usize) {
        let mut i = start + 2;
        let terminated = loop {
            match self.byte(i) {
                None => break false,
                Some(b'*') if self.byte(i + 1) == Some(b'/') => {
                    i += 2;
                    break true;
                }
                Some(_) => i += 1,
            }
        };
        self.pos = i;
        self.push(start, TokenKind::BlockComment { terminated });

        if !terminated {
            let span = self.span(start, self.pos);
            self.diagnose(
                Some(span),
                DiagnosticKind::UnterminatedComment,
                "block comment is never closed; the rest of the file is inside it".to_string(),
            );
        }
    }

    /// Statement-style comments (`* ... ;` and `%* ... ;`) run to the next
    /// semicolon. Quoting has no meaning inside them — `* don't do this ;` is
    /// one comment, not an unterminated string.
    fn scan_to_semicolon(&mut self, start: usize, skip: usize, kind: fn(bool) -> TokenKind) {
        let mut i = start + skip.min(self.bytes.len().saturating_sub(start)).max(1);
        let terminated = loop {
            match self.byte(i) {
                None => break false,
                Some(b';') => {
                    i += 1;
                    break true;
                }
                Some(_) => i += 1,
            }
        };
        self.pos = i;
        self.at_statement_start = terminated;
        self.push(start, kind(terminated));

        if !terminated {
            let span = self.span(start, self.pos);
            self.diagnose(
                Some(span),
                DiagnosticKind::UnterminatedComment,
                "statement-style comment has no terminating semicolon".to_string(),
            );
        }
    }

    fn scan_macro_word(&mut self, start: usize) {
        let mut i = start + 1;
        while is_ident_continue(self.byte(i)) {
            i += 1;
        }

        let name = self.text(start + 1, i).to_ascii_lowercase();
        if QUOTING_FUNCTIONS.contains(&name.as_str()) && self.byte(i) == Some(b'(') {
            self.scan_macro_quoted(start, i);
            return;
        }

        self.pos = i;
        self.at_statement_start = false;
        self.push(start, TokenKind::MacroCall);
    }

    /// `%str(...)` and friends, taken whole with balanced parentheses.
    fn scan_macro_quoted(&mut self, start: usize, open_paren: usize) {
        let mut depth = 0usize;
        let mut i = open_paren;
        let terminated = loop {
            match self.byte(i) {
                None => break false,
                Some(b'(') => {
                    depth += 1;
                    i += 1;
                }
                Some(b')') => {
                    depth -= 1;
                    i += 1;
                    if depth == 0 {
                        break true;
                    }
                }
                // `%(` escapes a parenthesis inside quoted text.
                Some(b'%')
                    if matches!(self.byte(i + 1), Some(b'(' | b')' | b'%' | b'\'' | b'"')) =>
                {
                    i += 2;
                }
                Some(_) => i += 1,
            }
        };

        self.pos = i;
        self.at_statement_start = false;
        self.push(start, TokenKind::MacroQuoted);

        if !terminated {
            let span = self.span(start, self.pos);
            self.diagnose(
                Some(span),
                DiagnosticKind::UnknownConstruct,
                "macro quoting function has unbalanced parentheses".to_string(),
            );
        }
    }

    /// `&name`, `&&name`, `&name.`. A single trailing dot terminates the
    /// reference and is consumed; in `&lib..ds` the second dot is a literal.
    fn scan_macro_var_ref(&mut self, start: usize) {
        let mut i = start;
        let mut ampersands = 0u8;
        while self.byte(i) == Some(b'&') {
            ampersands = ampersands.saturating_add(1);
            i += 1;
        }

        if !is_ident_start(self.byte(i)) {
            // A bare `&` is the logical operator, not a reference.
            self.pos = start + 1;
            self.at_statement_start = false;
            self.push(start, TokenKind::Punct);
            return;
        }

        while is_ident_continue(self.byte(i)) {
            i += 1;
        }

        let dot_terminated = self.byte(i) == Some(b'.');
        if dot_terminated {
            i += 1;
        }

        self.pos = i;
        self.at_statement_start = false;
        self.push(
            start,
            TokenKind::MacroVarRef {
                ampersands,
                dot_terminated,
            },
        );
    }

    /// A quoted run, with `''` and `""` as escapes. If an `n` follows the
    /// closing quote it is a name literal — an identifier, not a string.
    fn scan_quoted(&mut self, start: usize, quote_byte: u8) {
        let mut i = start + 1;
        let terminated = loop {
            match self.byte(i) {
                None => break false,
                Some(b) if b == quote_byte => {
                    if self.byte(i + 1) == Some(quote_byte) {
                        i += 2; // doubled quote: an escape, not the end
                    } else {
                        i += 1;
                        break true;
                    }
                }
                Some(_) => i += 1,
            }
        };

        let quote = if quote_byte == b'\'' {
            Quote::Single
        } else {
            Quote::Double
        };

        let is_name_literal = terminated
            && matches!(self.byte(i), Some(b'n' | b'N'))
            && !is_ident_continue(self.byte(i + 1));

        if is_name_literal {
            i += 1;
            self.pos = i;
            self.at_statement_start = false;
            self.push(start, TokenKind::NameLiteral { quote });
            return;
        }

        // The other constant suffixes belong to the literal too.
        //
        //     where astdt between '01JAN2023'd and '31DEC2023'd;
        //     flag  = '0A'x;
        //     stamp = '01JAN2024:00:00:00'dt;
        //
        // Only `n` was absorbed, so each of these lexed as a string followed
        // by a stray word. No wrong fact came of it — the extractor reads
        // these steps correctly either way — but a bare `d` standing where a
        // date constant was written is a trap for any rule that looks at
        // words near an expression, and the date form appears in every study
        // that subsets a period.
        //
        // `dt` is two letters and is checked first, so `'…'dt` does not lex
        // as a date constant with a trailing `t`.
        if terminated {
            let width = match (self.byte(i), self.byte(i + 1)) {
                (Some(b'd' | b'D'), Some(b't' | b'T')) if !is_ident_continue(self.byte(i + 2)) => 2,
                (Some(b'x' | b'X' | b'b' | b'B' | b'd' | b'D' | b't' | b'T'), next)
                    if !is_ident_continue(next) =>
                {
                    1
                }
                _ => 0,
            };
            i += width;
        }

        self.pos = i;
        self.at_statement_start = false;
        self.push(start, TokenKind::Str { quote, terminated });

        if !terminated {
            let span = self.span(start, self.pos);
            self.diagnose(
                Some(span),
                DiagnosticKind::UnterminatedString,
                "string literal is never closed; the rest of the file is inside it".to_string(),
            );
        }
    }

    fn scan_number(&mut self, start: usize) {
        let mut i = start;
        while matches!(self.byte(i), Some(b'0'..=b'9')) {
            i += 1;
        }
        // Only take the dot when a digit follows, so `1.;` keeps its terminator.
        if self.byte(i) == Some(b'.') && matches!(self.byte(i + 1), Some(b'0'..=b'9')) {
            i += 1;
            while matches!(self.byte(i), Some(b'0'..=b'9')) {
                i += 1;
            }
        }
        if matches!(self.byte(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(self.byte(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if matches!(self.byte(j), Some(b'0'..=b'9')) {
                i = j;
                while matches!(self.byte(i), Some(b'0'..=b'9')) {
                    i += 1;
                }
            }
        }
        self.pos = i;
        self.at_statement_start = false;
        self.push(start, TokenKind::Number);
    }

    fn scan_word(&mut self, start: usize) {
        let mut i = start;
        while is_ident_continue(self.byte(i)) {
            i += 1;
        }
        self.pos = i;

        if self.at_statement_start {
            self.pending_datalines = match self.text(start, i).to_ascii_lowercase().as_str() {
                "datalines" | "cards" => Some(DatalinesKind::Single),
                "datalines4" | "cards4" => Some(DatalinesKind::Quad),
                _ => None,
            };
        }

        self.at_statement_start = false;
        self.push(start, TokenKind::Word);
    }

    fn scan_semicolon(&mut self, start: usize) {
        self.pos = start + 1;
        self.at_statement_start = true;
        self.push(start, TokenKind::Semicolon);

        if let Some(kind) = self.pending_datalines.take() {
            self.scan_datalines(kind);
        }
    }

    /// Everything between a `datalines;` statement and its terminator line is
    /// raw data. It must never be tokenized as code — it routinely contains
    /// semicolons, quotes, and text that looks exactly like SAS statements.
    fn scan_datalines(&mut self, kind: DatalinesKind) {
        // The data begins on the next line; the tail of the datalines
        // statement's own line is whitespace.
        if let Some(eol) = self.find_line_end(self.pos) {
            let tail_is_blank = self.bytes[self.pos..eol]
                .iter()
                .all(|b| b.is_ascii_whitespace());
            if tail_is_blank {
                let start = self.pos;
                self.pos = eol + 1;
                self.push(start, TokenKind::Whitespace);
            }
        }

        let terminator = match kind {
            DatalinesKind::Single => ";",
            DatalinesKind::Quad => ";;;;",
        };

        let data_start = self.pos;
        let mut line = self.pos;
        let mut terminator_at = None;

        while line < self.bytes.len() {
            let end = self.find_line_end(line).unwrap_or(self.bytes.len());
            if self.text(line, end).trim() == terminator {
                terminator_at = Some(line);
                break;
            }
            line = end + 1;
        }

        match terminator_at {
            Some(at) => {
                if at > data_start {
                    self.pos = at;
                    self.push(data_start, TokenKind::DatalinesData { terminated: true });
                }
                self.pos = at;
                self.at_statement_start = true;
            }
            None => {
                if self.bytes.len() > data_start {
                    self.pos = self.bytes.len();
                    self.push(data_start, TokenKind::DatalinesData { terminated: false });
                    let span = self.span(data_start, self.pos);
                    self.diagnose(
                        Some(span),
                        DiagnosticKind::MissingStepTerminator,
                        format!(
                            "datalines block is never closed by a line containing `{terminator}`"
                        ),
                    );
                } else {
                    self.pos = self.bytes.len();
                }
            }
        }
    }

    // ------------------------------------------------------------- helpers

    fn byte(&self, at: usize) -> Option<u8> {
        self.bytes.get(at).copied()
    }

    fn text(&self, start: usize, end: usize) -> &str {
        // Token boundaries are always char boundaries: multi-byte sequences are
        // consumed whole by scan_word, or sit inside a string or comment.
        std::str::from_utf8(self.bytes.get(start..end).unwrap_or_default()).unwrap_or_default()
    }

    fn find_line_end(&self, from: usize) -> Option<usize> {
        self.bytes
            .get(from..)
            .and_then(|rest| rest.iter().position(|b| *b == b'\n'))
            .map(|offset| from + offset)
    }

    fn push(&mut self, start: usize, kind: TokenKind) {
        let end = self.pos;
        debug_assert!(
            end > start,
            "empty token would break the roundtrip property"
        );
        let span = self.span(start, end);
        self.tokens.push(Token {
            kind,
            start: start as u32,
            end: end as u32,
            span,
        });
    }

    fn span(&self, start: usize, end: usize) -> SourceSpan {
        let (line_start, col_start) = self.position(start);
        let (line_end, col_end) = self.position(end);
        SourceSpan {
            file: self.file,
            line_start,
            line_end,
            col_start,
            col_end,
        }
    }

    /// 1-based line, and 1-based byte offset within that line.
    fn position(&self, offset: usize) -> (u32, u32) {
        let offset = offset as u32;
        let index = self
            .line_starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1);
        let line_start = self.line_starts.get(index).copied().unwrap_or(0);
        (index as u32 + 1, offset - line_start + 1)
    }

    fn diagnose(&mut self, span: Option<SourceSpan>, kind: DiagnosticKind, message: String) {
        self.diagnostics.push(ParseDiagnostic {
            file: self.file,
            span,
            kind,
            message,
        });
    }
}

fn is_ident_start(b: Option<u8>) -> bool {
    matches!(b, Some(c) if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80)
}

fn is_ident_continue(b: Option<u8>) -> bool {
    matches!(b, Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80)
}

fn is_punct(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')'
            | b'['
            | b']'
            | b'{'
            | b'}'
            | b','
            | b'.'
            | b'='
            | b'+'
            | b'-'
            | b'*'
            | b'/'
            | b'<'
            | b'>'
            | b'!'
            | b'^'
            | b'~'
            | b'|'
            | b':'
            | b'@'
            | b'#'
            | b'$'
            | b'?'
            | b'\\'
            | b'&'
            | b'%'
            | b'`'
            | b';'
    )
}
