# SAS PARSING

The highest-risk part of Klew. Read this before writing any parser code.

---

## Why SAS is not a normal parsing problem

SAS is **two interleaved languages**:

1. **The macro facility** — `%macro`, `%let`, `&var`, `%if`, `%do`. A *text preprocessor*. It runs first and generates SAS code as text.
2. **Base SAS** — `data` and `proc` steps. What executes after macro expansion.

The consequence: **the text on disk is not the code that runs.** A single macro can generate a hundred data steps. A dataset name can be assembled at runtime from a variable that doesn't exist until execution.

Additional difficulties:

- **Context-sensitive statement boundaries.** `;` terminates statements — except inside strings, comments, and datalines blocks.
- **Two comment syntaxes.** `/* ... */` and `* ... ;`. The latter is a *statement*, so it swallows everything to the next semicolon.
- **Quote semantics differ.** `&var` resolves inside `"double quotes"` but not `'single quotes'`. The lexer must track which.
- **Datalines.** Raw data follows a `datalines;` statement until a lone `;`. It must not be tokenized as code.
- **Case insensitivity** for keywords, but names must preserve original casing for reporting.
- **Legacy encodings.** Latin-1 is common; invalid UTF-8 must not abort the run.
- **`%include`** pulls in arbitrary files, creating dependencies invisible from the file itself.

---

## The strategy: extract facts, not an AST

See `DECISIONS.md` D003. A full SAS AST is a multi-year project and most of it is irrelevant to Klew's output. We extract only what the graph needs.

This has a valuable property: **Klew works on code it doesn't fully understand.** An unrecognized PROC still contributes its name and its `data=`/`out=` options. Unparseable statements produce diagnostics without losing the surrounding block.

---

## Pass 1 — Structural scan

Identify top-level boundaries without deep parsing. Output: `Vec<Block>` with kind, span, and inner token range.

Recognize:

| Construct | Boundary |
|---|---|
| `%macro NAME(params);` … `%mend;` | macro definition |
| `data ...;` … `run;` | data step |
| `proc NAME ...;` … `run;` or `quit;` | proc step |
| `%include "path";` | single statement |
| `%let NAME = value;` | single statement |
| `libname LIBREF ...;` | single statement |
| `filename ...;` | single statement |

**Nesting:** macro definitions contain data/proc steps. Blocks nest; the structure is a tree, not a flat list.

**Unterminated steps:** SAS itself allows a `data` step to be implicitly terminated by the next `data` or `proc`. Handle this — missing `run;` is common in real code. Emit `MissingStepTerminator` and close the block at the next step start.

**Done when:** every macro definition and every step boundary in the fixture corpus is correctly identified, verified against a hand-written expectations file.

---

## Pass 2 — Fact extraction

Per block kind, extract only what the graph needs.

### Data steps

- **Output datasets** — from the `data` statement. May be multiple (`data a b c;`). Strip dataset options (`(drop= keep= where= rename=)`). `_NULL_` is a special case: no output.
- **Input datasets** — `set`, `merge`, `update`, `modify`. Also multiple.
- **By variables** — needed to recognize merge patterns and to detect redundant sorts.
- **Control flow tokens** — count `if`, `else if`, `do while`, `do until`, `select`/`when`, and boolean operators for cyclomatic complexity. Counting only; no expression parsing.
- **Nesting depth** — `do`/`end` pairs.
- **Macro variable references** — every `&name` and its span.

### Proc steps

- **Proc name** — always recorded, even if unknown.
- **Known options table** — a per-proc map of option names that carry datasets: `data=`, `out=`, `outdata=`, `base=`, `table=`. Build this incrementally, starting with the procs that dominate clinical code: `SORT`, `FREQ`, `MEANS`, `SUMMARY`, `TRANSPOSE`, `SQL`, `REPORT`, `PRINT`, `DATASETS`, `FORMAT`, `COMPARE`, `TABULATE`, `UNIVARIATE`, `LIFETEST`, `MIXED`, `LOGISTIC`.
- **Unknown proc** — record the name, extract `data=`/`out=` if present, emit `UnknownConstruct` diagnostic, continue.

### PROC SQL

Needs a light SQL sub-scan, not a full SQL parser:

- `create table X as select ... from Y [join Z]` → writes X, reads Y and Z
- `select ... from Y` without create → reads Y
- `insert into X` → writes X
- `delete from X` / `update X` → reads and writes X
- Nested subqueries: scan for all `from`/`join` sources at any depth

### Macro definitions

- Name, parameter list (positional vs. keyword), definition span
- Body is itself scanned by pass 1/2 — steps inside a macro are still steps

---

## Macro variable resolution

A scoped symbol table walked in source order.

**Scopes:**
- **Global** — `%let` outside any `%macro`
- **Local** — `%let` inside a `%macro`, plus that macro's parameters

**Resolution attempt** on each `&name`:

| Situation | Result |
|---|---|
| Name found in scope with a literal value | `ResolvedMacroVar` |
| Name found but value itself contains unresolved `&` | `PartiallyResolved` |
| Name not found in any visible scope | `Unresolvable { UnknownMacroVariable }` |
| Assigned via `call symput` | `Unresolvable { CallSymput }` |
| Value from `%sysfunc` / `%eval` | `Unresolvable { SysfuncComputed }` |
| `%let` inside `%if` | `Unresolvable { ConditionalAssignment }` |

**Explicitly out of scope for v1:** evaluating `%if` conditions, `%do` loop expansion, `&&double.&resolution`, macro-generated macro names. All yield `Unresolvable` with an appropriate reason.

**Name assembly:** `&lib..adsl` — note the double dot, where the first terminates the variable and the second is literal. If `lib` resolves to `raw`, the dataset is `RAW.ADSL` with `ResolvedMacroVar`. If not, `PartiallyResolved { known_part: ".ADSL" }`.

---

## Error recovery

**The rule:** on any unexpected token, emit a diagnostic, skip forward to the next statement boundary (`;` at nesting depth 0, outside strings and comments), and continue.

Never abort a file. Never abort the run. A file that fails entirely still contributes a diagnostic and a `Program` entity — the fact that a program is unparseable is itself information about the project.

**Guards:**
- Recursion depth limit (default 100) → `RecursionLimitReached`
- Maximum token count per file → truncate with a diagnostic rather than exhausting memory
- Encoding fallback: try UTF-8, fall back to Latin-1, emit `EncodingFallback`

---

## Acceptance criteria

**Lexer (Phase 1):**
- Zero panics across the fixture corpus and across fuzzed random input
- Token spans reconstruct the original file byte-for-byte
- Comments, strings, datalines, and macro tokens correct on all edge-case fixtures

**Structural parse (Phase 2):**
- 100% of macro definitions and step boundaries identified correctly against hand-written expectations
- Implicit step termination handled

**Fact extraction (Phase 3):**
- ≥95% correct input/output dataset identification on the fixture corpus
- Every failure produces a diagnostic — silent omission is the failure mode that matters most, because it produces a confidently wrong lineage

That last point deserves emphasis: **a missed dataset reference is worse than a crash.** A crash is visible. A silently incomplete lineage graph looks authoritative and is wrong. Design the tests around catching this.

---

## Deliberately out of scope for v1

- Variable-level lineage (which columns feed which)
- Expression semantics
- Macro expansion or simulation
- Format catalog contents
- `PROC FCMP` user functions
- SAS/IML, SAS/OR, and other specialized languages embedded in procs
- ODS output routing

Each of these is a legitimate future extension, and none blocks a useful v1.
