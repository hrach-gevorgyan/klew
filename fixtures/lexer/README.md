# Lexer fixtures

Category 1 of `docs/FIXTURES.md`. One file per edge case, deliberately minimal.
Written from scratch; no content derives from any real program.

Every file must satisfy the Phase 1 property: the token stream reconstructs the
file **byte-for-byte**. `.gitattributes` marks `fixtures/**` as `-text` so git
never rewrites line endings — all files are LF-only except `binary.sas`, which
is not text at all.

| File | Case | What the lexer must do |
|---|---|---|
| `nested_comments.sas` | `/* outer /* inner */ outer */` | SAS block comments do **not** nest — the comment ends at the first `*/`, leaving ` outer */` as code. A lexer that nests them silently swallows a statement. |
| `star_comments.sas` | `* ... ;` statement comments | Terminated by `;`, not by newline. One case holds `'a;b'` — the quoted semicolon still ends the comment, because quoting has no meaning inside a statement comment. |
| `quote_semantics.sas` | `&var` in `"` vs `'` | Macro references resolve inside double quotes only. Also covers `''` as an escaped apostrophe. |
| `unbalanced_quote.sas` | `* don't do this ;` | The apostrophe is inside a statement comment and must not open a string literal. This is the classic real-world SAS trap. |
| `datalines.sas` | Data block with `;`, quotes, and a line reading `run; data not_a_step;` | Everything between `datalines;` and the lone `;` is opaque raw text. No tokenizing, no statement boundaries. |
| `datalines_cards.sas` | `cards;` | Same handling as `datalines;`. (`cards4;`/`datalines4;` are a separate case, not covered here.) |
| `macro_tokens.sas` | `&var`, `&&ds&i`, `&ds1.`, `&lib..dm` | Trailing-dot termination: `&ds1.` yields the value with the dot consumed; `&lib..dm` yields the value, a consumed dot, then a literal `.dm`. |
| `mixed_case.sas` | `DATA` / `data` / `DaTa` | Keywords match case-insensitively; the token must retain the original casing for spans and output. |
| `latin1.sas` | Bytes `0xE9`, `0xB0` | Not valid UTF-8. Must fall back to Latin-1 and emit `DiagnosticKind::EncodingFallback`, not fail. |
| `binary.sas` | NUL bytes, `0xFF 0xFE`, control characters | A file that is not source at all. No panic; a diagnostic and no tokens of consequence. |
| `no_trailing_newline.sas` | Last line unterminated | Spans must not assume a trailing `\n`. |
| `empty.sas` | Zero bytes | Empty token stream, no diagnostic beyond nothing to do. |
| `long_line.sas` | One line, ~1 MB | No per-line buffering assumptions, no quadratic behaviour. |
