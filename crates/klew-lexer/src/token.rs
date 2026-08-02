use klew_model::SourceSpan;

/// Which quote a literal used. It decides macro semantics downstream: `&var`
/// resolves inside `"` and stays literal inside `'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quote {
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Encoding {
    Utf8,
    /// The bytes were not valid UTF-8 and were decoded as Latin-1.
    Latin1,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenKind {
    /// Spaces, tabs, newlines. Emitted so the token stream covers every byte.
    Whitespace,
    /// `/* ... */`. SAS block comments do **not** nest.
    BlockComment {
        terminated: bool,
    },
    /// `* ... ;` — a statement, so it runs to the next semicolon regardless of
    /// quotes. Only recognised at a statement boundary; elsewhere `*` is
    /// multiplication.
    StatementComment {
        terminated: bool,
    },
    /// `%* ... ;`
    MacroComment {
        terminated: bool,
    },
    /// A quoted literal. The content is kept whole — any `&name` inside is part
    /// of this token and is rescanned by `klew-sas`, which knows whether the
    /// quote makes it a reference.
    Str {
        quote: Quote,
        terminated: bool,
    },
    /// `'text'n` — an identifier that happens to be quoted, not a string.
    NameLiteral {
        quote: Quote,
    },
    /// An identifier or keyword, original casing preserved.
    Word,
    Number,
    /// `&name`, `&&name`, `&name.` — `ampersands` counts the leading `&`, and
    /// a single trailing dot is consumed as the terminator.
    MacroVarRef {
        ampersands: u8,
        dot_terminated: bool,
    },
    /// `%name`, including `%macro`, `%let`, `%if`.
    MacroCall,
    /// `%str(...)`, `%nrstr(...)`, `%bquote(...)` and friends, with balanced
    /// parentheses. Held as one opaque token: a `;` inside does not end a
    /// statement and an `&` inside may not be a reference.
    MacroQuoted,
    /// Raw data between `datalines;`/`cards;` and its terminator. Never
    /// tokenized as code.
    DatalinesData {
        terminated: bool,
    },
    Semicolon,
    /// Any other single byte of punctuation.
    Punct,
    /// A byte that fits nothing above — control characters, NULs, stray bytes
    /// from a binary file.
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    /// Byte offset into [`crate::LexResult::source`], not into the raw file —
    /// the two differ when a Latin-1 fallback happened.
    pub start: u32,
    /// Exclusive.
    pub end: u32,
    pub span: SourceSpan,
}

impl Token {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        let (start, end) = (self.start as usize, self.end as usize);
        source.get(start..end).unwrap_or_default()
    }

    /// True for tokens that carry no meaning for the parser but must still be
    /// present for the byte-for-byte property.
    pub fn is_trivia(&self) -> bool {
        matches!(
            self.kind,
            TokenKind::Whitespace
                | TokenKind::BlockComment { .. }
                | TokenKind::StatementComment { .. }
                | TokenKind::MacroComment { .. }
        )
    }
}
