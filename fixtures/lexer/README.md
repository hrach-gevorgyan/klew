# Lexer fixtures

> **Not executed.** No file here has been run through SAS; all of it was
> validated by reading. It is illustrative input for Klew's parser, not working
> clinical code. See [fixtures/README.md](../README.md) for what that means and
> what remains to be done.

Category 1 of `docs/FIXTURES.md`. One file per edge case, deliberately minimal.
Written from scratch; no content derives from any real program.

Every file must satisfy the Phase 1 property: the token stream reconstructs the
file **byte-for-byte**. `.gitattributes` marks `fixtures/**` as `-text` so git
never rewrites line endings — all files are LF-only except `binary.sas`, which
is not text at all.

| File | Case | What the lexer must do |
|---|---|---|
| `nested_comments.sas` | `/* outer /* inner */ outer */` | SAS block comments do **not** nest — the comment ends at the first `*/`, leaving ` outer */` as code. A lexer that nests them silently swallows a statement. |
| `star_comments.sas` | `* ... ;` statement comments | Terminated by `;`, not by newline. The apostrophe in `don't` is harmless here because no semicolon precedes it. |
| `comment_quote_hazard.sas` | A `;` inside quotes inside a `*` comment | The comment ends at the FIRST `;` — quoting does not protect it — and the stranded apostrophe then opens a string that swallows real code. This is the hazard SAS's own docs warn about, and Klew must reproduce it rather than paper over it. |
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

## Second wave

The cases above are the ones a tutorial covers. These four are the ones that
actually break lexers written against real clinical SAS.

| File | Case | What the lexer must do |
|---|---|---|
| `macro_quoting.sas` | `%str(;)`, `%nrstr(&x)`, `%bquote`, `%superq`, `%*` comment | A semicolon inside `%str()` does **not** end a statement and an ampersand inside `%nrstr()` is **not** a macro reference. Scanning for bare `;` or `&` gets both wrong, and the damage is silent: the statement boundary moves and every span after it is off. `%*` is a macro comment ending at `;` |
| `name_literals.sas` | `'ae log'n`, `"double quoted"n` | A name literal is an identifier, not a string. Treating `'Adverse Events 2024'n` as a string literal loses a dataset reference outright. These appear wherever data came from Excel or a CRO extract |
| `semicolons_everywhere.sas` | `;` in every non-terminating position, plus `;;;` | Statement boundaries decide every downstream span. Includes doubled quotes (`''`, `""`) inside strings, which is how SAS escapes them |
| `datalines_cards4.sas` | `datalines4;` / `cards4;` | Terminated by **four** semicolons, so a data line may itself be `;`. Handling only the two-token form truncates the block and resumes tokenizing inside the data |
