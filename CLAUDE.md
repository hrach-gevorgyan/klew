# CLAUDE.md — Klew

Local-first static analysis for clinical programming codebases (SAS, later R).
A *clew* is Ariadne's thread — traces you out of the labyrinth, origin of the word "clue."

**Positioning:** Pinnacle 21 checks your data. Klew checks your code.

**This repo is public and open source.** Never commit client code, real study data, real paths, or company names. Fixtures are written from scratch, never sanitized from real files.

---

## Read before working

| Doc | When |
|---|---|
| `docs/CONSTRAINTS.md` | Always. Non-negotiable. |
| `docs/ROADMAP.md` | Start of every session — find the current phase gate. |
| `docs/ARCHITECTURE.md` | Any cross-crate work. |
| `docs/DATA-MODEL.md` | Anything touching types. |
| `docs/SAS-PARSING.md` | Lexer or parser work. |
| `docs/RULES-CATALOG.md` | Findings work. |
| `docs/TESTING.md` | Always — tests are not optional. |
| `docs/GLOSSARY.md` | Naming anything user-facing. |
| `docs/DECISIONS.md` | Before proposing an architectural change. |

Read only what the current task needs. Don't load all of them every session.

---

## Hard rules

1. **No network.** No `reqwest`, `hyper`, `ureq`, `tokio` net features. No telemetry, no update checks. CI fails if a networking crate appears in `cargo tree`. A loopback save server existed for a desktop app that has since been removed (D050–D052); nothing shipped today binds a socket. See `CONSTRAINTS.md` C1 before reaching for one again.
2. **No AI/LLM in this codebase.** Analysis is parsing, graph traversal, arithmetic. Finding text is template-generated from structured evidence.
3. **No panics on user input.** No `unwrap()`, `expect()`, or panicking indexing in any path touching parsed files.
4. **No silent skipping.** An unhandled construct emits a `ParseDiagnostic`. Never `.ok()` away a case that should be reported. *This is the most dangerous failure mode in the project* — a missed dataset reference produces a confidently wrong lineage graph.
5. **Every finding carries a `SourceSpan`.** No exceptions.
6. **No new dependency without asking.** Every crate is a constraint question.
7. **One phase per session.** Never write the parser and the graph together — the fact output is a contract that must be frozen first.
8. **`schema_version` changes require a `DECISIONS.md` entry.**

---

## Working agreement

**Before code:** state the phase gate from `ROADMAP.md` in one line. For non-trivial work, state a plan in one short paragraph. Wait for confirmation on anything spanning multiple files.

**Order:** test first, then implementation. On parser and graph work this is mandatory — writing the test first proves the requirement was understood before 400 lines get built on a misreading.

**Scope:** implement exactly what was asked. No bonus features, no speculative abstractions, no "while I was here." Unplanned code is untested surface area.

**When a doc and the code disagree:** stop and ask. Don't pick one silently.

**When stuck:** say so and ask. Don't produce plausible code that compiles but wasn't understood.

**Never delete from `viewer/app.js` programmatically.** No script that finds a
boundary and cuts — no brace matching, no text markers, no line ranges. Exact
string replacement only, one function at a time. It is a single 4000-line scope
with no compiler behind it, so a boundary that is off by one brace silently
takes the neighbours with it, and nothing fails until a card stops rendering.

This has happened three times. The worst removed nine render functions; the
most recent asked for four and took fifteen, including `el`, the DOM helper
every card is built with.

After any deletion there, diff the function list against git before doing
anything else:

```bash
git show HEAD:viewer/app.js | grep -oE "function [A-Za-z_$]+" | sort > /tmp/before.txt
grep -oE "function [A-Za-z_$]+" viewer/app.js | sort > /tmp/after.txt
comm -23 /tmp/before.txt /tmp/after.txt
```

Exactly the intended names, or `git checkout viewer/app.js` and start again.
The smoke harness catches a name defined twice or never called; it cannot
catch a whole group removed together, because then nothing calls them either.

---

## Communication

Be terse. This is a solo project with limited review bandwidth — every word of filler costs attention that should go to reading diffs.

- No preamble, no "Great question," no summary of what was just asked
- Report what changed and what the test result was; skip narration of the process
- Bullet lists over paragraphs for status
- Don't re-explain code that's in the diff
- Flag concerns in one sentence, not three paragraphs
- If something is fine, say nothing about it

**Good:** `Added lexer datalines handling. 3 tests, all pass. Note: cards4 variant not handled — separate fixture needed.`

**Bad:** A paragraph explaining what datalines are, followed by a summary of the implementation approach, followed by a list of what might be done next.

---

## Rust practice

**Errors**
- `thiserror` in library crates, `anyhow` only in `klew-cli`
- Parse problems are `ParseDiagnostic` *values in the output*, not `Err` returns — a broken file is data about the project, not a failed run
- Only two fatal errors exist: project path missing, output path unwritable

**Types**
- Newtypes for IDs (`FileId`, `EntityId`) — never bare `u32` across an API
- Model enums are non-exhaustive where consumers must tolerate future variants
- Derive `Debug`, `Clone`, `PartialEq`, `Serialize`, `Deserialize` on model types
- No `pub` field on anything with an invariant

**Style**
- Prefer boring code. This runs in a regulated industry and will be read by skeptics.
- No trait abstraction until there are two real implementations
- No generics for a single concrete case
- Functions do one thing; if a name needs "and," split it
- Iterator chains over manual loops, but not at the cost of readability

**Performance**
- Correct single-threaded first. Measure before parallelizing.
- `rayon` for file-level parsing only, when profiling justifies it
- Targets: 100 programs < 2s, 1k < 20s, 10k < 5min

**Hygiene**
- `cargo clippy -- -D warnings` clean before any commit
- `cargo fmt` before any commit
- No `#[allow(...)]` without a comment explaining why

---

## Tests

Tests are written in the same session as the code. Not "later."

| Layer | Tool | Where |
|---|---|---|
| Pure functions | `#[test]` | Metrics, normalization, resolution |
| Extraction & findings | `insta` snapshots | Parser facts, finding text |
| Invariants | `proptest` | Lexer byte-for-byte roundtrip |
| Robustness | `cargo-fuzz` | Lexer, parser — no panic, no hang |
| Correctness | Golden JSON | Hand-written expected graphs |

**The critical property:** lexer tokens reconstruct input byte-for-byte. Every downstream span depends on it.

**Every rule needs two fixtures:** one that triggers it, one near-miss that must not. The near-miss is the one that matters — anyone can make a rule fire.

**But the pair is necessary, not sufficient.** Measured over this project's
whole history, a `RULES/{ID}_trigger.sas` fixture has **never once** found a
defect. It cannot: it is written by the same person, in the same sitting, to
make that rule fire. It proves the detector works on the shape its author had
in mind. Every defect ever found here came from one of three things:

1. reading the rule against a **realistic study**, not a fixture
2. reading the **report** as the person it lands on
3. grepping for a **shape** across all rules at once

So a rule is not done when its two fixtures pass. It is done when it has been
run against `xyz001_study` and its output read as a statistical programmer
would read it — is this row work, or noise? That question has found more
defects than every other method combined.

**Assert requirements, not behaviour.** `assert!(result.is_ok())` is not a
test. Neither is `assert_eq!(count, 9)` where 9 is whatever the code printed
when the test was written — that freezes a bug into the suite and makes the
suite defend it. This has happened here: `assert_eq!(adlb.errors, 9)` held a
misclassification in place until somebody read the log by hand.

Every number in an assertion must be derivable from the requirement, and the
comment above it must say how. If you cannot say why the number is what it is
without running the code, the test is recording, not checking.

**Test the measurement, not only the rule that reads it.** A metric with no
test of its own is a rule that cannot be trusted, because a wrong measurement
looks exactly like a correct rule. `comment_ratio` was exercised only through
DOC003, and for as long as both existed it counted no file header at all — so
the best-documented programs in a study scored worst, and both the metric and
the rule looked fine.

**Golden expectations are hand-written from reading the SAS.** Never generated from Klew's own output — that just freezes bugs into the suite permanently.

---

## Comments and docs

**Comment why, never what.** The code says what.

```rust
// BAD
// increment the counter
count += 1;

// GOOD
// SAS allows implicit step termination — a `data` statement closes any
// open step. Missing `run;` is common in real code and not an error.
if next_is_step_start { close_current_block(); }
```

Comment these, always:
- SAS quirks that look like bugs (quote semantics, statement-style comments, implicit termination)
- Any deviation from a spec doc, with the reason
- Non-obvious algorithm choices
- Anything a future session would otherwise "fix" and break

**Doc comments** (`///`) on public API items only. One line unless the item has a real gotcha. No doc comments on private helpers with self-evident names.

**Don't write:** module-level essays, changelogs in comments, commented-out code, TODOs without context, restatements of the type signature.

**Update docs when scope changes, not before.** Documenting a future phase's design in advance produces text that's wrong by the time it's needed. Document what exists and what's decided — nothing speculative.

---

## Audit checkpoints

At the end of each phase, run and report:

```bash
cargo clippy -- -D warnings
cargo fmt --check
cargo test --workspace
cargo tree | grep -E "reqwest|hyper|ureq|tokio" || echo "network clean"
cargo audit
./scripts/shipped-crates.sh   # nothing flagged may be in the Windows build
grep -rn "unwrap()\|expect(" crates/*/src --include=*.rs || echo "no panics"
```

Then state: gate criteria met (list each), what's untested, what was deferred and why.

Do not mark a phase complete because the code compiles. Complete means the gate criteria in `ROADMAP.md` are demonstrably met.

---

## Workspace

```
crates/
├── klew-model/     types only, no logic — the shared contract
├── klew-lexer/     bytes → tokens, no semantics
├── klew-sas/       structural parse + fact extraction
├── klew-r/         (v1.5)
├── klew-graph/     petgraph construction, lineage, traversal
├── klew-metrics/   complexity, duplication, staleness — pure functions
├── klew-findings/  rule registry: facts → findings
├── klew-report/    JSON + self-contained HTML
└── klew-cli/       binary: `klew` — the only shipped front end
viewer/             Svelte + D3 report bundle
fixtures/           test corpora, written from scratch
docs/               specs
```

**Dependency direction is one-way.** `klew-model` depends on nothing but serde. Nothing depends on `klew-cli` — no analysis logic may live in a binary where no test can reach it. A cycle won't compile — keep it that way.

There was a `klew-app` desktop front end; it went through several complete rewrites (native Win32, WebView2, a setup screen with a loopback save server) and was removed rather than rewritten a fourth time — see D044 through D052 in `DECISIONS.md` before starting a new one. That log is the design discussion; do not skip it and re-litigate settled dead ends.

---

## The core design decision

SAS is two interleaved languages: a macro *text preprocessor* and Base SAS. The text on disk is not the code that runs, and full macro expansion is intractable.

**We do not expand macros.** Every entity and edge carries a `Resolution`: `Literal`, `ResolvedMacroVar`, `PartiallyResolved`, or `Unresolvable`.

**Unresolvable references are a high-severity finding**, not a failure. "Lineage cannot be verified here" is exactly what an audit needs surfaced. This turns the hardest limitation into the product's most valuable output.

**We do not build a full AST.** Pass 1 finds block structure; pass 2 extracts only the facts the graph needs. This is what makes the project achievable by one person — see `DECISIONS.md` D003.
