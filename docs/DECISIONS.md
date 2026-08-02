# DECISIONS

Architecture decision record. Every non-obvious choice, with the reasoning — not just the conclusion. Future-you and any AI agent working on this will need to know *why*, or they will "fix" a deliberate decision.

**Format:** each entry is numbered, dated, and states Context → Decision → Consequences. Decisions are append-only; superseded ones are marked, not deleted.

---

## D001 — Rust as the implementation language
**Status:** accepted

**Context:** Klew must ship as a single binary with no runtime, no installation, and no admin rights, and must never crash on malformed input. It parses potentially large codebases.

**Decision:** Rust.

**Consequences:** Static single-binary output with no runtime dependency. Memory safety and exhaustive error handling by default, which directly serves the never-panic requirement. Good parsing ecosystem. Cost: slower initial development than a scripting language, and a smaller pool of clinical programmers who could contribute. Accepted — correctness and deployability matter more than contribution volume here.

---

## D002 — Hand-written lexer and recursive-descent parser, not a parser generator
**Status:** accepted

**Context:** SAS interleaves two languages: the macro preprocessor and Base SAS. Statement boundaries depend on context (datalines, quoted strings, comments). The grammar is not cleanly expressible in LALR or PEG form.

**Decision:** Hand-written lexer plus a hand-written, error-recovering recursive-descent parser.

**Consequences:** Full control over error recovery, which is essential — grammar-generated parsers typically fail hard on malformed input, and Klew must continue. Cost: more code to write and test. Rejected alternatives: `nom` (poor fit for the context-sensitivity), `tree-sitter` (would require writing a full SAS grammar, same difficulty plus a C dependency).

---

## D003 — Extract facts, do not build a full AST
**Status:** accepted — **this is the decision that makes the project tractable**

**Context:** A complete SAS AST would require modelling the entire language: every statement type, every proc, every option, every function. That is a multi-year effort and most of it is irrelevant to Klew's output.

**Decision:** Two-pass extraction. Pass 1 identifies block structure (macro definitions, data/proc boundaries, includes, librefs, `%let`). Pass 2 extracts only the facts the graph needs from each block: input/output datasets, by-variables, control-flow counts, macro variable references, PROC SQL sources.

**Consequences:** v1 is achievable by one person. Klew can analyse code it doesn't fully understand — an unrecognized proc still contributes its name and its `data=`/`out=` options. Cost: some analyses are permanently out of reach (variable-level lineage, expression analysis). Accepted; those were never v1 goals. If variable-level lineage is ever needed, it is a separate deeper pass, not a rewrite.

---

## D004 — The resolution ladder instead of macro expansion
**Status:** accepted

**Context:** SAS macro variables mean `data &dsname;` cannot always be statically resolved. Full macro expansion requires implementing a SAS macro interpreter, and even then `call symput` and `%sysfunc` produce values only known at runtime.

**Decision:** No expansion, no symbolic execution. A scoped symbol table tracks statically visible `%let` assignments and macro parameters. Every entity and edge carries a `Resolution`: `Literal`, `ResolvedMacroVar`, `PartiallyResolved`, or `Unresolvable`.

**Consequences:** Klew is honest about what it knows. Unresolvable references become finding `TRACE001` — "lineage cannot be verified here" — which turns the hardest limitation into a genuinely valuable audit output. Cost: lineage in heavily macro-driven codebases will be partial. That is the truth about those codebases, and reporting it is correct behaviour.

---

## D005 — `AuditResult` JSON is a versioned public contract
**Status:** accepted

**Context:** The HTML viewer consumes it. Future tooling will consume it. Any commercial layer built on top consumes it. Users will script against it.

**Decision:** `audit.json` carries a `schema_version` following semver. Breaking changes require a major bump and an entry in this file. The JSON is the only interface between the analysis engine and anything downstream.

**Consequences:** Forces clean separation between analysis and presentation. Enables anything to be built on top without touching the core. Cost: schema changes become deliberate rather than casual.

---

## D006 — Self-contained single-file HTML report
**Status:** accepted

**Context:** Reports must open from a `file://` path inside a Citrix session with no server, no internet, and no installed viewer. They may be emailed or attached to a QC package.

**Decision:** One HTML file with the JS bundle, CSS, and the audit JSON all inlined. No CDN, no external fonts, no network requests of any kind.

**Consequences:** Works anywhere, travels as a single artifact. Cost: larger file, and the JSON is embedded in something a user might forward — hence the `--no-snippets` option for omitting source text.

---

## D007 — No AI in the Community core
**Status:** accepted

**Context:** LLM-generated analysis cannot be verified against source and carries hallucination risk. Klew's credibility in a regulated industry rests on determinism.

**Decision:** No inference, no model loading, no generated prose in the Community codebase. Finding text is template-generated from structured evidence.

**Consequences:** Every output is reproducible and checkable. Binary stays small, runtime stays fast, security review stays simple. Any AI-assisted work happens strictly downstream of `audit.json`, in a separate codebase, and is not this repository's concern.

---

## D008 — Project boundary defines internal vs. external
**Status:** accepted

**Context:** `%include` and macro calls frequently reference shared corporate macro libraries outside the study directory.

**Decision:** The scanned root is the boundary. References resolving outside it are marked external and reported (`TRACE002`, `TRACE003`) rather than followed.

**Consequences:** Predictable scope and runtime; no accidental traversal into unrelated directories. External dependencies are surfaced as an explicit audit concern, which is correct — a study depending on an unversioned external macro library *is* a traceability risk. Users needing wider scope can point Klew at a wider root.

---

## D009 — Risk scores must expose their components
**Status:** accepted

**Context:** A single opaque number shown to a lead or auditor will be challenged, and correctly so.

**Decision:** Every composite score displays its inputs and weights. Weights live in a documented config file with published defaults.

**Consequences:** Defensible in a meeting. Tunable per organization. Cost: more UI surface and more explaining — worth it.

---

## D010 — Findings are project health, never individual performance
**Status:** accepted

**Context:** A tool that ranks programs by "badness" is one small step from ranking programmers. If Klew is perceived that way, programmers will resist it and adoption dies.

**Decision:** No per-author aggregation, no leaderboards, no author-based scoring in default output. Git authorship is used only for staleness and bus-factor risk, never to attribute findings to people.

**Consequences:** Safe to adopt bottom-up. This constrains some analyses that would otherwise be easy to build, deliberately.

---

## D011 — SAS first, R later
**Status:** accepted

**Context:** Both matter in clinical programming, but SAS dominates regulated submission work and is the harder parsing problem.

**Decision:** v1 is SAS-only. R support is a separate crate in v1.5, reusing the same model and resolution ladder.

**Consequences:** Faster to a useful v1. Forces the data model to be language-agnostic from the start, which is the right design anyway. Cost: R-first shops get no value until v1.5.

---

## D012 — ParsedFile frozen; macro parameters bind at call sites
**Status:** accepted
**Date:** 2026-08-03

**Context:** Phase 3 had to settle two things before the graph builder could
be written. First, `ParsedFile` is the boundary between parsing and everything
downstream, and ARCHITECTURE.md requires it frozen before Phase 4 or the two
co-evolve into a tangle. Second, `expected.toml` assumed a macro body is
analysed once per call site with its parameters bound, while SAS-PARSING.md
puts macro expansion out of scope — the two documents disagreed.

**Decision:** `ParsedFile { file, blocks, facts, diagnostics }` is frozen, with
`Fact` non-exhaustive so variants can be added without breaking consumers.

Macro bodies are walked once per call site with parameters bound to the
arguments that call passed. This is resolution, not expansion: `%do` loop
bounds and `%if` conditions are still never evaluated, and a macro nothing in
the file calls is walked once with its parameters unbound, yielding
PartiallyResolved names rather than nothing at all.

**Consequences:** Lineage is verifiable in macro-driven code, which is all
real clinical code — resolution coverage on the fixture corpus went from
unusable to complete. Costs a recursion guard, a call-site expansion cap, and
re-walking a body once per call, which is fine at clinical codebase sizes.

Rejected: full expansion, which would mean simulating the macro processor and
is the multi-year project D003 exists to avoid. Also rejected: body-only
analysis, which is simpler and strictly honest but reports almost no
verifiable lineage on any study that uses a macro library.

---

## Template for new entries

```
## D0XX — <short title>
**Status:** proposed | accepted | superseded by D0YY
**Date:** YYYY-MM-DD

**Context:** what situation forced a choice

**Decision:** what was chosen

**Consequences:** what this makes easy, what it makes hard, what was rejected and why
```
