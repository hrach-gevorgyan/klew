# Fixtures

The test corpus for `docs/FIXTURES.md`. Everything here is written from
scratch — no file derives from a real study, sanitized or otherwise.

| Directory | Files | Category | Gates |
|---|---|---|---|
| `lexer/` | 17 | 1 — tokenization edge cases | Phase 1 |
| `parser/` | 24 | 2 — structure and extraction, with `expected.toml` | Phases 2–3 |
| `resolution/` | 13 | 3 — macro variable resolution, with `expected.toml` | Phase 3 |
| `rules/` | — | 4 — one trigger and one near-miss per rule | Phase 6 (not written yet) |
| `projects/` | 51 | 5 — whole projects | Phases 4–8 |

The four projects answer four different questions:

| Project | Question |
|---|---|
| `simple_study/` | Is the graph *exactly* right when everything is easy? |
| `clean_study/` | Does Klew stay quiet on genuinely good code? |
| `messy_study/` | Does it find the real problems in realistic code? |
| `broken_study/` | Does it survive code that does not even compile? |

`clean_study/` is the one most projects skip and the one that decides whether
anyone keeps the tool switched on. A rule that fires there fires on every
well-run study.

`.gitattributes` marks `fixtures/**` as `-text`: line-ending translation would
break the lexer's byte-for-byte reconstruction property and corrupt the Latin-1
and binary files. All files are LF-only except the deliberately binary ones.

## Expectations are hand-written

`parser/expected.toml` and `resolution/expected.toml` were written by reading
the SAS, not by running Klew. Expectations generated from a tool's own output
only freeze that tool's bugs into its test suite permanently. The same rule
applies to the project golden files when they arrive in Phase 4.

Each entry records the trap in its file, because the trap is the reason the
file exists and it is not always visible from the SAS alone.

## Neutral naming

Study `ABC-001`, compound `DRUGX`, sites `SITE01`, subjects `ABC-001-0001`,
paths `/data/study/...`. The Windows and UNC paths in `messy_study` are
deliberate HARD001 material and are equally fictional.
