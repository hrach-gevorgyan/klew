# ARCHITECTURE

## Workspace

```
klew/
├── Cargo.toml                # workspace root
├── crates/
│   ├── klew-model/           # shared types: entities, edges, findings, AuditResult
│   ├── klew-lexer/           # tokenization, no semantics
│   ├── klew-sas/             # SAS structural parse + fact extraction
│   ├── klew-r/               # R parser (v1.5)
│   ├── klew-graph/           # graph construction, lineage, traversal
│   ├── klew-metrics/         # complexity, duplication, staleness
│   ├── klew-findings/        # rule registry: facts → findings
│   ├── klew-report/          # JSON + self-contained HTML emit
│   └── klew-cli/             # binary: `klew`
├── viewer/                   # Svelte + D3 report bundle
├── fixtures/                 # sanitized SAS test corpora
└── docs/                     # public-facing docs (README, CONTRIBUTING, ARCHITECTURE)
```

## Dependency direction

Strictly one-way. No cycles. Enforced by review and by the fact that a cycle won't compile.

```
klew-lexer ──► klew-sas ──┐
                          ├──► klew-graph ──► klew-metrics ──► klew-findings ──► klew-report ──► klew-cli ──► klew-app
klew-lexer ──► klew-r ────┘

                    klew-model  ◄── everything
```

`klew-model` depends on nothing but serde.

`klew-app` — the desktop window — is the only thing that depends on `klew-cli`,
and it uses one module of it: `pipeline`, which is one audit from folder to
written report. The rule used to read "nothing depends on `klew-cli`", and it
existed to stop analysis logic settling inside a binary where no test can reach
it. That part still holds. What changed is that there are two front ends now, a
terminal and a window, and an audit that behaved differently depending on which
one started it would be indefensible in a regulated setting. So the audit lives
in `pipeline` and both call it; the front ends hold argument parsing and a
folder picker, and nothing else.

`klew-app` sets a study up and runs the audit; it does not draw the report. The
report is HTML and opens in a real browser, which is what reads HTML — a
native review screen was tried (D049) and covered a fifth of one of the
report's six menus. What the app still does after the audit is start a
loopback-only HTTP server (`server.rs`, D050) bound to `127.0.0.1`, alive only
while the window is, so the report — served as an ordinary origin instead of
an opaque `file://` one — can save a reviewer's decisions back into the study
folder. This is the one exception to `CONSTRAINTS.md` C1; see that entry and
D050 before assuming it covers anything else.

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
  klew-report ─────────────► audit.json  +  audit.html
```

Each stage consumes the previous stage's output and nothing else. This is what makes the pipeline testable — you can feed hand-written facts into the graph builder without running the parser.

## Crate responsibilities

**klew-model** — Type definitions only, no logic. `Entity`, `Edge`, `Finding`, `Resolution`, `SourceSpan`, `AuditResult`, `ParseDiagnostic`, severity and category enums. Serde derive. This is the vocabulary everything else speaks; freeze it early and change it deliberately.

**klew-lexer** — Bytes to tokens. Handles comments (`/* */` and `* ... ;`), string literals with correct macro-resolution semantics (`&var` resolves in `"` not `'`), macro tokens (`%name`, `&name`, `&&name`, trailing-dot termination), datalines blocks as opaque raw text, statement terminators outside strings/comments, case-insensitive keywords with original casing preserved. Language-agnostic where possible; SAS-specific where necessary.

**klew-sas** — Two passes (see `SAS-PARSING.md`). Pass 1 finds structure, pass 2 extracts facts. Owns the macro variable symbol table and resolution logic. Emits `ParseDiagnostic` on anything it cannot handle and continues.

**klew-graph** — Builds the `petgraph` structure from facts. Deduplicates datasets by normalized `LIB.NAME`. Resolves include and call edges against known entities. Provides lineage traversal (backward and forward), fan-in/fan-out, orphan detection, cycle detection via `tarjan_scc`, and topological ordering where acyclic.

**klew-metrics** — Pure functions over facts and graph. Cyclomatic complexity, nesting depth, LOC and effective LOC, macro parameter counts, comment ratio, hardcoding density, staleness (file mtime, optional `git2`), duplication via normalized rolling-hash token windows, and the composite risk score with its component breakdown.

**klew-findings** — A registry of `Rule` implementations. Each rule reads an `AnalysisContext` (graph + metrics + facts) and emits findings with severity, evidence, and locations. Finding text is generated from templates over structured evidence — never free prose. This is the extension point: new checks are new rules, not changes elsewhere.

**klew-report** — Serializes `AuditResult` to `audit.json`, and inlines it with the viewer bundle into a single self-contained `audit.html`. Handles `--no-snippets` by omitting source text while keeping spans.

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
pub trait Rule {
    fn id(&self) -> RuleId;
    fn category(&self) -> FindingCategory;
    fn evaluate(&self, ctx: &AnalysisContext) -> Vec<Finding>;
}
```

`ParsedFile` is the most important boundary in the system. Freeze its shape before writing the graph builder, or the two will co-evolve into a tangle.

## Concurrency

File-level parsing is embarrassingly parallel — use `rayon` for the lexer and parser stages. Graph construction is sequential (shared mutable state, ordering matters for macro variable scoping). Metrics are parallel per entity. Duplication detection is a global pass.

Do not parallelize prematurely. Get it correct single-threaded, measure, then parallelize the parse stage if needed. A 500-program study is not large by static-analysis standards.

## Performance targets

Not a primary goal, but the tool must feel usable:

- 100 programs: under 2 seconds
- 1,000 programs: under 20 seconds
- 10,000 programs: under 5 minutes

If a study exceeds these, profile before optimizing. Correctness first.

## Error handling

- `Result` everywhere in library crates; the CLI is the only place errors become messages
- `thiserror` for library error types, `anyhow` acceptable in the CLI only
- Parse problems are `ParseDiagnostic` values in the output, not `Err` returns — a broken file is data about the project, not a failure of the run
- The only fatal errors: project path doesn't exist, output path unwritable
