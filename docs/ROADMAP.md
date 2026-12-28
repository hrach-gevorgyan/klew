# ROADMAP

**Where it stands**

| Phase | | Status |
|---|---|---|
| 0–7 | Foundation, lexer, parser, facts, graph, metrics, findings, report | Built |
| 8 | v1.0 release | **Not met.** Klew is a draft |

What Phase 8 still needs: a run on a genuine study by somebody permitted to do
it, one person other than the author using it without help, and the fixtures
executed in real SAS. Two known gaps in the analysis also come first: `WORK`
datasets are matched by name across unrelated programs, and QC coverage is
matched by dataset name only.

The phases below are the plan as it was written. Where the build went another
way, `DECISIONS.md` says why.

---

Phases with hard acceptance gates. **Do not start a phase until the previous gate is met.** The gates exist because each stage's output is the next stage's input — building on an unverified foundation means debugging two layers at once.

---

## Phase 0 — Foundation

**Build:** Cargo workspace, all crate skeletons with correct dependency direction, `klew-model` fully defined per `DATA-MODEL.md`, serde derives, `klew.toml` config loading with documented defaults, `DECISIONS.md` seeded with D001–D011.

**Also:** assemble the fixture corpus (see `FIXTURES.md`). This gates Phase 1 and only you can produce it.

**Gate:**
- `cargo build --workspace` and `cargo clippy` clean
- Every model type round-trips through JSON in tests
- `schema_version` set to `0.1.0`
- Fixture corpus: at least 10 programs, written from scratch, covering the ugly cases
- No networking crate anywhere in `cargo tree`

**Risk tier:** `[SAFE]` — pure type definitions.

---

## Phase 1 — Lexer

**Build:** `klew-lexer`. Byte-level tokenization with spans. Comments (both syntaxes), string literals with correct quote semantics, macro tokens, datalines as opaque blocks, statement terminators, case-insensitive keywords preserving original casing, encoding fallback.

**Gate:**
- Zero panics across the entire fixture corpus
- Token spans reconstruct each source file **byte-for-byte** (property test)
- Fuzzing with random bytes: no panic, no hang, no unbounded memory
- Edge-case fixtures pass: nested comments, `*` comments, unbalanced quotes, datalines containing semicolons, Latin-1 file, 50MB single-line file
- Snapshot tests established

**Risk tier:** `[REVIEW]`

**Note:** do not proceed to parsing until the byte-for-byte reconstruction property holds. Every downstream span depends on it.

---

## Phase 2 — Structural parse

**Build:** `klew-sas` pass 1. Block identification: macro definitions, data/proc boundaries, `%include`, `%let`, `libname`, `filename`. Nesting. Implicit step termination. Error recovery to statement boundaries.

**Gate:**
- 100% of macro definitions and step boundaries in fixtures identified correctly against a hand-written expectations file
- Implicit termination (missing `run;`) handled with a diagnostic
- Malformed files produce diagnostics and partial results, never a failed run
- Nesting tree correct for macros containing steps

**Risk tier:** `[REVIEW]`

---

## Phase 3 — Fact extraction

**Build:** `klew-sas` pass 2. Dataset in/out per step, dataset options stripped, by-variables, control-flow counts, macro variable references, PROC SQL sub-scan, known-proc option table, macro variable symbol table and the resolution ladder.

**Gate:**
- **≥95% correct** input/output dataset identification across the corpus, measured against hand-written expectations
- **Zero silent omissions** — every unextracted reference produces a diagnostic
- Resolution levels correct: literal, resolved, partial, unresolvable each verified on dedicated fixtures
- PROC SQL: create/select/join/insert sources correct
- `ParsedFile` shape reviewed and **frozen** before Phase 4 begins

**Risk tier:** `[REVIEW]`

**This is the highest-risk gate.** A silently missed dataset reference produces a confidently wrong lineage graph, which is worse than no graph. Test for omission specifically, not just accuracy.

---

## Phase 4 — Graph and lineage

**Build:** `klew-graph`. Entity deduplication by normalized name, edge construction, include and call resolution, project boundary handling. Traversal: backward and forward lineage, fan-in/out, orphan detection, `tarjan_scc` cycle detection, topological ordering.

**Gate:**
- Produced graph matches a hand-authored expected graph JSON exactly, including resolution levels, for at least 3 fixture projects
- Lineage trace correct on a known multi-step chain (raw → SDTM → ADaM → output)
- Cycles detected and reported, never hang
- Dataset normalization correct: bare names become `WORK.NAME`, case-insensitive matching, no fragmentation
- External references marked, not followed

**Risk tier:** `[REVIEW]`

---

## Phase 5 — Metrics

**Build:** `klew-metrics`. Complexity, nesting, LOC, comment ratio, hardcoding density, staleness (mtime), duplication via normalized rolling hash, composite risk score with components.

**Gate:**
- Metric functions unit-tested against hand-computed values
- Duplication threshold calibrated against real fixtures — boilerplate headers must not dominate results
- Risk score components always populated, weights loaded from config
- Graceful degradation verified: no mtime available

**Risk tier:** `[SAFE]` for metric math, `[REVIEW]` for duplication detection.

---

## Phase 6 — Findings

**Build:** `klew-findings`. Rule trait, registry, all v1 rules from `RULES-CATALOG.md`, template-generated detail text, severity computation, cost estimation, config-driven enable/disable and severity override.

**Gate:**
- Every rule has a positive fixture and a near-miss negative fixture
- Detail text deterministic — snapshot tested
- No rule produces a finding without a `SourceSpan`
- False positive rate acceptable on a real project: run against a realistic study and review every finding by hand. If more than ~20% are noise, tune before proceeding.

**Risk tier:** `[REVIEW]`

---

## Phase 7 — Report

**Build:** `klew-report` (JSON + self-contained HTML), `viewer/`, `klew-cli`.

**Viewer sections:** project summary with resolution coverage, findings table filterable by severity and category, interactive dependency graph, lineage explorer, per-program drill-down with risk component breakdown.

**Gate:**
- `audit.html` opens from a `file://` path with no network access and renders fully
- No external requests of any kind (verify with devtools offline)
- `--no-snippets` omits source text while retaining spans
- `audit.json` validates against the documented schema
- Graph rendering usable at 500+ nodes (cluster or filter as needed)
- Viewer refuses to render an incompatible `schema_version` rather than misrendering

**Risk tier:** `[RISKY]` — handles source content.

---

## Phase 8 — v1.0 release

**Build:** README, CONTRIBUTING, LICENSE, public architecture docs, Windows/Linux/macOS release binaries, install-free distribution.

**Gate — the real one:**
- Run Klew against a genuine study, on a machine allowed to hold it, and produce a report you would show a colleague without apologizing for it
- Someone other than you runs it successfully with no help
- It surfaces at least one thing about that project that wasn't already known
- Zero crashes across every fixture and every real project tested

That last set is the actual bar. Everything before it is preparation.

---

## Explicitly out of scope for v1

Deferred deliberately, listed so they don't creep in:

- Variable-level lineage
- Macro expansion or simulation
- Any AI or LLM feature
- Multi-project aggregation
- Historical trend tracking
- Any network feature, including update checks
- IDE integration
- CI/CD integration
- Automatic fixing or refactoring

Several of these are good ideas. None belongs in v1.

---

## Sequencing note

Phases 0–3 are roughly two-thirds of the total effort and produce nothing visible. This is the point where a project like this usually gets abandoned or short-cut. The parser is the product; a beautiful report over unreliable facts is worthless.
