# FIXTURES

The test corpus. **This is the one deliverable nobody else can produce for you** — it requires knowing what real clinical SAS actually looks like, and it must be created under NDA constraints.

It gates Phase 1. Build it during Phase 0.

---

## Current status — written, not executed

The corpus exists (`fixtures/`, 105 SAS files as of Phase 0) but **none of it
has been run through SAS**. There is no SAS session in this project's
development environment, so every program was validated by reading.

That is sufficient for Phases 1–3, which only ever see the text. It is not
sufficient to claim Klew's lineage is correct, because nothing has confirmed
that these programs would produce the lineage the expectations describe.

Outstanding work, to be scheduled before the Phase 8 release gate:

1. Execute every fixture in a real SAS session; fix what does not compile,
   leaving `broken_study/` deliberately broken and recording per file whether
   it is meant to run at all.
   *Harness written (`fixtures/harness/`), never run. The per-file intent is
   recorded in `fixtures/harness/MANIFEST.md`, by reading — not confirmed.*
2. Build a small synthetic input database — a few dozen subjects across
   `RAW.DEMOG`, `RAW.AELOG`, `RAW.VITALS`, `RAW.LABS` and the control tables —
   so `simple_study/` and `clean_study/` execute start to finish.
   *Done for `RAW.DEMOG` and `RAW.AELOG`, which is all those two projects
   read (`fixtures/harness/make_inputs.sas`). `messy_study` and
   `abc001_study` need more — the list is in the manifest.*
3. Reconcile the real lineage against `parser/expected.toml`,
   `resolution/expected.toml` and the Phase 4 golden graphs. Any disagreement
   is a bug in one of them; finding out which is the point of the exercise.
4. Same discipline for the R fixtures in Phase 9.

Writing the harness has already paid for itself once without a SAS session
involved: auditing `fixtures/harness/` with Klew found a parser defect that
loses every macro defined after a semicolon-less macro call. Running new SAS
through Klew is itself a test, and one the fixture corpus was too tidy to
apply — it has no such call.

`fixtures/README.md` carries this note for anyone reading the corpus directly.

---

## Sanitization — read before writing anything

Fixtures live in a **public repository, permanently, in git history**. A mistake here cannot be undone by deleting a file.

**Never include:**
- Real study IDs, protocol numbers, compound or drug names
- Client, sponsor, CRO, or employer names
- Real subject data — including values that merely look plausible if they came from a real file
- Real file paths, server names, network shares, usernames
- Comments containing names, emails, ticket numbers, or internal system references
- Anything identifying a therapeutic area in combination with other details

**Strongly preferred: write fixtures from scratch.**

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
└── projects/               # whole projects with golden expected output
    ├── simple_study/
    ├── messy_study/
    └── broken_study/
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
5–8 programs, everything literal and resolvable, one clean lineage chain.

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
15–20 programs. Shared macro library via `%include`, macro-driven dataset names (some resolvable, some not), duplicated logic across programs, one dead macro, one high-fan-in macro, one circular include, hardcoded paths, an inconsistently documented program.

Purpose: exercise every rule and every resolution level together, the way real code does.

### `broken_study/` — the survival test
Deliberately malformed: unterminated string, missing `%mend`, file that's actually binary, truncated mid-statement, unresolvable everything, a `%include` pointing to a nonexistent file.

Purpose: Klew must produce a partial report with diagnostics and never crash. This fixture is the practical expression of constraint C4.

---

## Golden expectations

For each project, hand-write `expected/graph.json` and `expected/findings.json` **by reading the SAS**, not by running Klew.

This is tedious. It is also the only test that catches a graph that is subtly wrong while nothing crashes. Generating expectations from Klew's own output just freezes existing bugs into the test suite permanently.

Start with `simple_study` — small enough to hand-write completely. Do `messy_study` incrementally, adding expectations as each phase lands.

---

## Minimum to unblock Phase 1

You do not need all of this before starting. To pass Phase 1's gate you need:

- All of Category 1 (lexer edge cases) — roughly 13 small files
- `broken_study/` — the crash-resistance fixture
- `simple_study/` programs (expectations can come in Phase 4)

That is a few hours of focused work and it unblocks everything else. The rest can accumulate as the phases require them.
