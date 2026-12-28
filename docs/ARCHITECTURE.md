# ARCHITECTURE

## Workspace

```
klew/
├── Cargo.toml                # workspace root
├── crates/
│   ├── klew-model/           # shared types: entities, edges, findings, AuditResult
│   ├── klew-lexer/           # tokenization, no semantics
│   ├── klew-sas/             # SAS structural parse + fact extraction
│   ├── klew-graph/           # graph construction, lineage, traversal
│   ├── klew-metrics/         # complexity, duplication, staleness
│   ├── klew-findings/        # rule registry: facts → findings
│   ├── klew-report/          # JSON + self-contained HTML + review workbook
│   └── klew-cli/             # binary: `klew` — the only shipped front end
├── viewer/                   # plain JS + CSS, inlined into audit.html
├── fixtures/                 # SAS test corpora, written from scratch
├── fuzz/                     # cargo-fuzz targets, a workspace of their own
└── docs/                     # these documents
```

## Dependency direction

Strictly one-way. No cycles. Enforced by review and by the fact that a cycle won't compile.

```
klew-lexer ──► klew-sas ──► klew-graph ──► klew-metrics ─┬─► klew-findings ─┬─► klew-cli
                                                          └─► klew-report ───┘

                    klew-model  ◄── everything
```

`klew-model` depends on nothing but serde. Nothing depends on `klew-cli` —
no analysis logic may live in a binary where no test can reach it.

## Data flow

```
project directory
      │
      ▼
  file discovery ──────────► FileId registry, encoding detection
      │
      ▼
  klew-lexer ──────────────► Vec<Token> with SourceSpans
      │
      ▼
  klew-sas pass 1 ─────────► Vec<Block>  (macro defs, data/proc boundaries, includes, %let, libname)
      │
      ▼
  klew-sas pass 2 ─────────► Vec<Fact>   (dataset in/out, control-flow counts, macro var refs)
      │
      ▼
  klew-graph ──────────────► DiGraph<Entity, Edge> + lineage index
      │
      ▼
  klew-metrics ────────────► per-entity metrics, clone groups, project metrics
      │
      ▼
  klew-findings ───────────► Vec<Finding> with severity + evidence
      │
      ▼
  klew-report ─────────────► audit.json  +  audit.html  +  audit.xlsx
```

Each stage consumes the previous stage's output and nothing else. This is what makes the pipeline testable — you can feed hand-written facts into the graph builder without running the parser.

## Crate responsibilities

**klew-model** — Type definitions only, no logic. `Entity`, `Edge`, `Finding`, `Resolution`, `SourceSpan`, `AuditResult`, `ParseDiagnostic`, severity and category enums. Serde derive. This is the vocabulary everything else speaks; freeze it early and change it deliberately.

**klew-lexer** — Bytes to tokens. Handles comments (`/* */` and `* ... ;`), string literals with correct macro-resolution semantics (`&var` resolves in `"` not `'`), macro tokens (`%name`, `&name`, `&&name`, trailing-dot termination), datalines blocks as opaque raw text, statement terminators outside strings/comments, case-insensitive keywords with original casing preserved. Language-agnostic where possible; SAS-specific where necessary.

**klew-sas** — Two passes (see `SAS-PARSING.md`). Pass 1 finds structure, pass 2 extracts facts. Owns the macro variable symbol table and resolution logic. Emits `ParseDiagnostic` on anything it cannot handle and continues.

**klew-graph** — Builds the `petgraph` structure from facts. Deduplicates datasets by normalized `LIB.NAME`. Resolves include and call edges against known entities. Provides lineage traversal (backward and forward), fan-in/fan-out, orphan detection, cycle detection via `tarjan_scc`, and topological ordering where acyclic.

**klew-metrics** — Pure functions over facts and graph. Cyclomatic complexity, nesting depth, LOC and effective LOC, macro parameter counts, comment ratio, hardcoding density, staleness (file modification time), duplication via normalized rolling-hash token windows, and the composite risk score with its component breakdown.

**klew-findings** — A registry of `Rule` implementations. Each rule reads an `AnalysisContext` (graph + metrics + facts) and emits findings with severity, evidence, and locations. Finding text is generated from templates over structured evidence — never free prose. This is the extension point: new checks are new rules, not changes elsewhere.

**klew-report** — Serializes `AuditResult` to `audit.json`, inlines it with the viewer bundle into a single self-contained `audit.html`, and renders `audit.xlsx` — the workbook a reviewer actually edits (D053). Handles `--no-snippets` by omitting source text while keeping spans.

**klew-cli** — Argument parsing, config loading, file discovery, progress output, orchestration. Thin; all logic lives in the library crates so it can be tested without the binary.

## Key interfaces

```rust
// klew-sas output — the contract between parsing and everything downstream
pub struct ParsedFile {
    pub file: FileId,
    pub blocks: Vec<Block>,
    pub facts: Vec<Fact>,
    pub diagnostics: Vec<ParseDiagnostic>,
}

// klew-findings extension point
pub trait Rule: Send + Sync {
    fn id(&self) -> RuleId;
    fn name(&self) -> &'static str;         // what the check is called on screen
    fn looks_for(&self) -> &'static str;
    fn category(&self) -> FindingCategory;
    fn default_severity(&self) -> Severity;
    fn evaluate(&self, context: &AnalysisContext) -> Vec<Draft>;
    // …plus defaults: kind, aggregation, summary, enabled_by_default, cannot_check
}
```

A rule returns drafts. The registry gives them ids, applies severity overrides
and suppressions, and merges occurrences into cards, so no rule can get those
wrong. `cannot_check` lets a rule say why it did not run, which the report shows
instead of a pass.

`ParsedFile` is the most important boundary in the system. Its shape is frozen: change it deliberately, not as a side effect of graph work.

## Performance

Everything runs on one thread. It has not needed more: on one development PC
the 102-program `tuv001_study` takes about 0.1 seconds, and about 1,100 programs
take 1.2 seconds. Measure before parallelizing; file-level parsing is the stage
that would split cleanly.

Targets, if a study ever gets near them:

- 100 programs: under 2 seconds
- 1,000 programs: under 20 seconds
- 10,000 programs: under 5 minutes (not yet measured)

## Error handling

- `Result` everywhere in library crates; the CLI is the only place errors become messages
- `thiserror` for error types
- Parse problems are `ParseDiagnostic` values in the output, not `Err` returns — a broken file is data about the project, not a failure of the run
- The only fatal errors: project path doesn't exist, output path unwritable
