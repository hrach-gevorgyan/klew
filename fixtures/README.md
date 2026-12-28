# Fixtures

The test corpus for `docs/FIXTURES.md`. Everything here is written from
scratch — no file derives from a real study, sanitized or otherwise.

> ## ⚠ Status: never executed
>
> **No file in this corpus has been run through SAS.** There is no SAS session
> in this project's development environment, so every program here has been
> validated by reading it, not by executing it. Treat the corpus as
> **illustrative input for Klew's parser**, not as working clinical code.
>
> What that means in practice:
>
> - The SAS is *syntactically* representative and the constructs are real, but
>   a program may not run end to end: variables can be referenced before they
>   exist, a `merge` may assume a sort that is not there, formats may be applied
>   where the catalog is not in scope.
> - No input data exists. The `RAW.*`, `CONTROL.*`, `REF.*` and `DICT.*`
>   datasets are named but never created anywhere.
> - The derivations are plausible, not validated. Nothing here should be copied
>   into a real study, and no output implied by these programs has been checked
>   against anything.
> - `expected.toml` records what **Klew** must extract from the text. It is a
>   statement about parsing, not a statement about what SAS would do at run time.
>
> This is a deliberate trade-off, not an oversight: to test a parser the corpus
> only has to exercise the *text*, and text is all a parser sees. It becomes a
> real limitation the moment anyone wants to check that Klew's lineage matches
> what SAS actually does.
>
> ### What still needs doing
>
> 1. Run every fixture through a real SAS session and fix whatever does not
>    compile — keeping the deliberate breakage in `broken_study/` untouched, and
>    recording per file whether it is *meant* to run.
> 2. Build a small synthetic input database (a few dozen subjects across
>    `RAW.DEMOG`, `RAW.AELOG`, `RAW.VITALS`, `RAW.LABS` and the control tables)
>    so `simple_study/` and `clean_study/` can execute start to finish.
> 3. Capture the resulting real lineage and reconcile it against the
>    hand-written expectations. Any disagreement is a bug in one of them, and
>    finding out which is exactly the point.
>
> Until step 3 is done, a passing Klew test proves the parser agrees with a
> human reading of the text — which is worth having, and is less than proving
> the lineage is correct.

| Directory | What it holds |
|---|---|
| `lexer/` | Tokenization edge cases |
| `parser/` | Structure and extraction, with hand-written `expected.toml` |
| `resolution/` | Macro variable resolution, with hand-written `expected.toml` |
| `rules/` | One trigger and one near-miss per rule |
| `logs/` | Run logs, for the log checks |
| `harness/` | Runs the corpus through a real SAS session. Never executed |
| `projects/` | Whole studies |

The six projects answer six different questions:

| Project | Question |
|---|---|
| `simple_study/` | Is the graph *exactly* right when everything is easy? |
| `clean_study/` | Does Klew stay quiet on genuinely good code? |
| `messy_study/` | Does it find the real problems in realistic code? |
| `broken_study/` | Does it survive code that does not even compile? |
| `abc001_study/` | Do the thresholds make sense at a realistic size? |
| `tuv001_study/` | Is the output useful on something that looks like a whole study? |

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
applies to the project golden files.

Each entry records the trap in its file, because the trap is the reason the
file exists and it is not always visible from the SAS alone.

## Neutral naming

Studies `ABC-001` and `TUV-001`, compound `DRUGX`, sites `SITE01`, subjects `ABC-001-0001`,
paths `/data/study/...`. The Windows and UNC paths in `messy_study` are
deliberate HARD001 material and are equally fictional.
