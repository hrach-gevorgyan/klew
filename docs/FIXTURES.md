# FIXTURES

The SAS that Klew is tested on, and the rules for adding to it.

---

## Current status — written, not executed

The corpus is about 390 SAS files, and **none of it has been run through SAS**.
There is no SAS session in this project's development environment, so every
program was validated by reading it.

That is enough to test a parser, which only ever sees the text. It is not enough
to claim Klew's lineage is correct, because nothing has confirmed that these
programs produce the lineage the expectations describe.

Outstanding before 1.0:

1. Execute the fixtures in a real SAS session and fix what does not compile,
   leaving `broken_study/` deliberately broken. *The harness is written
   (`fixtures/harness/`) and has never been run.*
2. Finish the synthetic input data. *Done for `simple_study` and
   `clean_study`. The rest is listed in `fixtures/harness/MANIFEST.md`.*
3. Compare the real lineage with the hand-written expectations. Any disagreement
   is a bug in one of them; finding out which is the point.

---

## Safety — read before writing anything

Fixtures live in a **public repository, permanently, in git history**. A mistake here cannot be undone by deleting a file.

**Never include:**
- Real study IDs, protocol numbers, compound or drug names
- Client, sponsor, CRO, or employer names
- Real subject data — including values that merely look plausible if they came from a real file
- Real file paths, server names, network shares, usernames
- Comments containing names, emails, ticket numbers, or internal system references
- Anything identifying a therapeutic area in combination with other details

**Write every fixture from scratch. Never sanitize a real one.**

Sanitizing a real program is riskier than it feels. Structure itself can identify a study — an unusual derivation sequence, a distinctive macro architecture, a specific set of endpoints. Find-and-replace changes names but not shape.

Writing from scratch is slower and is the only fully safe option. You know what real code looks like; reproduce the *patterns* without reproducing any actual file.

**Use neutral naming:** study `ABC-001`, compound `DRUGX`, sites `SITE01`, subjects `ABC-001-0001`, paths `/data/study/raw`.

---

## Structure

```
fixtures/
├── lexer/                  # single files, lexer edge cases
├── parser/                 # single files, extraction cases
├── resolution/             # macro variable resolution cases
├── rules/                  # one triggering + one near-miss per rule
├── logs/                   # run logs
├── harness/                # runs the corpus through a real SAS session
└── projects/               # whole studies
    ├── simple_study/       # 8 programs, golden graph
    ├── clean_study/        # 8, the false-positive control
    ├── messy_study/        # 24, realistic problems
    ├── broken_study/       # 11, must survive
    ├── abc001_study/       # 51, realistic size
    └── tuv001_study/       # 102, a whole Phase III study; every rule fires
```

---

## Category 1 — Lexer (`fixtures/lexer/`)

One file per case, deliberately minimal.

| File | Tests |
|---|---|
| `nested_comments.sas` | `/* outer /* inner */ outer */` |
| `star_comments.sas` | `* this is a comment ;` including one containing a semicolon in a string |
| `quote_semantics.sas` | `&var` inside `"..."` vs `'...'` |
| `unbalanced_quote.sas` | Apostrophe inside a comment: `* don't do this ;` |
| `datalines.sas` | Datalines block containing `;` and quotes |
| `datalines_cards.sas` | `cards;` variant |
| `macro_tokens.sas` | `&var`, `&&var`, `&var.`, `&lib..ds` |
| `latin1.sas` | Non-UTF-8 bytes |
| `no_trailing_newline.sas` | Last line without `\n` |
| `empty.sas` | Zero bytes |
| `long_line.sas` | One line, ~1MB |
| `binary.sas` | Actually binary content |
| `mixed_case.sas` | `DATA`, `data`, `DaTa` |

---

## Category 2 — Parser (`fixtures/parser/`)

| File | Tests |
|---|---|
| `implicit_termination.sas` | `data` step with no `run;` followed by another `data` |
| `multiple_outputs.sas` | `data a(drop=x) b(keep=y) c;` |
| `merge_by.sas` | `merge` with `by` and `in=` |
| `set_multiple.sas` | `set a b c;` |
| `null_step.sas` | `data _null_;` |
| `nested_macro.sas` | Macro containing several data/proc steps |
| `macro_in_macro.sas` | Nested `%macro` definitions |
| `proc_sql_simple.sas` | `create table x as select ... from y` |
| `proc_sql_join.sas` | Multiple joins |
| `proc_sql_subquery.sas` | Nested subqueries |
| `proc_sql_insert.sas` | `insert into` |
| `unknown_proc.sas` | A PROC not in the known-options table |
| `known_procs.sas` | SORT, FREQ, MEANS, TRANSPOSE, REPORT, COMPARE |
| `dataset_options.sas` | `where=`, `rename=`, `keep=`, `drop=` |

Each needs a hand-written expectations file listing exactly which datasets are read and written.

---

## Category 3 — Resolution (`fixtures/resolution/`)

| File | Expected |
|---|---|
| `let_resolved.sas` | `ResolvedMacroVar` |
| `let_conditional.sas` | `Unresolvable { ConditionalAssignment }` |
| `call_symput.sas` | `Unresolvable { CallSymput }` |
| `sysfunc.sas` | `Unresolvable { SysfuncComputed }` |
| `undefined_var.sas` | `Unresolvable { UnknownMacroVariable }` |
| `partial.sas` | `PartiallyResolved { known_part: "_ADSL" }` |
| `macro_param.sas` | Parameter resolves within macro scope |
| `scope_shadowing.sas` | Local `%let` shadows global |
| `double_ampersand.sas` | `&&var&i` → `Unresolvable` |

---

## Category 4 — Rules (`fixtures/rules/`)

Per rule, two files:

```
rules/
├── DUP001_trigger.sas       # must produce the finding
├── DUP001_nearmiss.sas      # similar but must NOT produce it
├── DEAD001_trigger.sas
├── DEAD001_nearmiss.sas
...
```

Near-miss fixtures matter more than trigger fixtures. Anyone can make a rule fire; the hard part is not firing on legitimate code. A rule without a near-miss test is untested.

---

## Category 5 — Projects (`fixtures/projects/`)

### `simple_study/` — the golden baseline
8 programs, everything literal and resolvable, one clean lineage chain.

```
simple_study/
├── programs/
│   ├── 01_setup.sas          # libname, %let
│   ├── 02_sdtm_dm.sas        # raw → SDTM.DM
│   ├── 03_sdtm_ae.sas        # raw → SDTM.AE
│   ├── 04_adam_adsl.sas      # SDTM.DM → ADAM.ADSL
│   ├── 05_adam_adae.sas      # SDTM.AE + ADAM.ADSL → ADAM.ADAE
│   └── 06_tlf_ae_summary.sas # ADAM.ADAE → output
└── expected/
    ├── graph.json
    └── findings.json
```

Purpose: verify the graph is exactly right when everything is easy. If Klew can't get this perfect, nothing else matters.

### `messy_study/` — the realistic case
24 files. Shared macro library via `%include`, macro-driven dataset names (some resolvable, some not), duplicated logic across programs, one dead macro, one high-fan-in macro, one circular include, hardcoded paths, an inconsistently documented program.

Purpose: exercise every rule and every resolution level together, the way real code does.

### `broken_study/` — the survival test
Deliberately malformed: unterminated string, missing `%mend`, file that's actually binary, truncated mid-statement, unresolvable everything, a `%include` pointing to a nonexistent file.

Purpose: Klew must produce a partial report with diagnostics and never crash. This fixture is the practical expression of constraint C4.

---

## Golden expectations

For each project, hand-write `expected/graph.json` and `expected/findings.json` **by reading the SAS**, not by running Klew.

This is tedious. It is also the only test that catches a graph that is subtly wrong while nothing crashes. Generating expectations from Klew's own output just freezes existing bugs into the test suite permanently.

Start with `simple_study` — small enough to hand-write completely. Do `messy_study` incrementally, adding expectations as each phase lands.

### `tuv001_study/` — the one to read before calling anything done
A complete made-up Phase III oncology trial: protocol, SAP, CRF, SDTM, ADaM,
tables, QC, logs and a submission package. It is built for plausibility first,
and it is where most real defects in Klew have been found. See
[its README](../fixtures/projects/tuv001_study/README.md).
