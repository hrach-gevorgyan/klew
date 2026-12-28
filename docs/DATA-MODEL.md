# DATA MODEL

The contents of `klew-model`. This is the contract every other crate codes against and the shape of `audit.json`. Define it first; change it deliberately.

---

## Identifiers

```rust
pub struct FileId(pub u32);
pub struct EntityId(pub u32);
pub struct FindingId(pub u32);
pub struct RuleId(pub Cow<'static, str>);   // stable string, e.g. "DUP001"
```

Numeric IDs for graph efficiency. `AuditResult.files` maps `FileId` to a relative path — paths appear once in the output, not on every span. Ids start at 0, so a consumer must compare against null, not test for truthiness.

---

## Source location

```rust
pub struct SourceSpan {
    pub file: FileId,
    pub line_start: u32,     // 1-based
    pub line_end: u32,
    pub col_start: u32,      // 1-based, byte offset within line
    pub col_end: u32,
}
```

Every entity, edge, finding, and diagnostic carries at least one. A finding without a span is a bug (see `CONSTRAINTS.md` C5).

---

## Resolution

The core honesty mechanism (see `DECISIONS.md` D004).

```rust
pub enum Resolution {
    /// Name known exactly: `data adsl;`
    Literal,
    /// Resolved from a statically visible %let or macro parameter
    ResolvedMacroVar { source: SourceSpan, resolved_from: String },
    /// Part of the name known: `&prefix._adsl` → "_ADSL" known
    PartiallyResolved { known_part: String, raw_text: String },
    /// Computed at runtime (call symput, %sysfunc, conditional %let)
    Unresolvable { raw_text: String, reason: UnresolvableReason },
}

pub enum UnresolvableReason {
    RuntimeMacroVariable,
    CallSymput,
    SysfuncComputed,
    ConditionalAssignment,
    UnknownMacroVariable,
    Other,
}
```

`reason` matters: it lets `TRACE001` explain *why* lineage is unverifiable, which is far more actionable than the bare fact.

---

## Entities

```rust
pub enum EntityKind {
    Program,          // a .sas file
    Macro,            // %macro definition
    Dataset,          // logical dataset, keyed LIB.NAME
    Library,          // libref
    MacroVariable,
    Format,           // PROC FORMAT catalog entry
    ExternalFile,     // %include target outside project
    Output,           // a deliverable: a table, listing, figure or export
}

pub struct Entity {
    pub id: EntityId,
    pub kind: EntityKind,
    pub name: String,          // normalized: uppercased for SAS, LIB.NAME for datasets
    pub raw_name: String,      // as written in source
    pub resolution: Resolution,
    pub defined_at: Option<SourceSpan>,   // None for datasets — they're referenced, not declared
    pub is_external: bool,     // outside the project boundary
    pub is_synthetic: bool,    // identity fabricated by Klew — see below
    pub role: Option<ProgramRole>,        // None for anything that is not a program
    pub params: Vec<String>,              // a macro's parameters, as written
    pub value_count: Option<u32>,         // how many values a format defines
    pub stage: Option<DataStage>,         // see "The four stages"
    pub metrics: Option<EntityMetrics>,
}

pub enum ProgramRole {
    Setup, MacroLibrary, Driver, Production, QC, Output, Adhoc, Unclassified,
}
```

**`is_synthetic`** (D031). An unresolvable reference is keyed by where it
appears, so `&OUT` in two macro bodies becomes two nodes named
`&OUT@MACROS/M_CORE.SAS:42`. Merging them would draw an edge between unrelated
programs, which is a fabricated claim and worse than a missing one. They stay
in the graph and are excluded from every count and every list a person reads.

**`role`** is attached when the report is assembled, not during graph
construction — a rule reading `entity.role` during evaluation always sees
`None`, which is how QC010 came to be written so that it could never fire.

**Normalization rules:** SAS identifiers uppercase. Datasets always `LIB.NAME`; a bare `adsl` becomes `WORK.ADSL`. Normalization is what makes deduplication work — get it wrong and the graph fragments.

---

## Edges

```rust
pub enum EdgeKind {
    Calls,          // program/macro → macro
    Includes,       // program → file
    Reads,          // program → dataset
    Writes,         // program → dataset
    Defines,        // program → macro
    UsesMacroVar,   // program/macro → macro variable
    UsesFormat,     // program → format applied in a FORMAT statement
    AssignsLibref,  // program → library
}

pub struct Edge {
    pub from: EntityId,
    pub to: EntityId,
    pub kind: EdgeKind,
    pub at: SourceSpan,
    pub resolution: Resolution,
    pub context: Option<StepContext>,   // which data/proc step produced this
}

pub struct StepContext {
    pub step_kind: StepKind,     // DataStep | Proc(name) | MacroBody
    pub step_span: SourceSpan,
    pub via_macro: Option<String>,   // the macro whose body this came from
}
```

`context` is what lets the report say "read at line 42, inside the PROC SORT at line 40" rather than just a line number.

---

## The four stages

```rust
pub enum DataStage { Collected, Standardised, Analysis, Result }
```

Every clinical study is built in the same four stages and the industry names
them the same way everywhere, so that vocabulary is what a lineage picture
should be drawn in — it is the one thing a study lead, a statistician and a
regulator already share.

It is also what makes a chain readable. `ChainLink.stage` turns thirteen
datasets into three groups: thirteen nodes is a graph dump, `ADAE from SDTM.AE
from RAW.AE` is a sentence.

Derived from the library name, and `None` where Klew has no basis for an
opinion. A study with a library called `derived` gets no stage for it rather
than the closest guess: a picture that files a dataset under the wrong stage is
read as fact, one that leaves it unplaced is read as a gap, and only the second
is true. `WORK` is deliberately absent — scratch space is not a stage, and the
chain already skips it.

---

## The run, as a person describes it

```rust
pub struct RunOrder {
    pub bands: Vec<RunBand>,              // what the report shows
    pub waves: Vec<Vec<EntityId>>,        // the dependency levels behind it
    pub undetermined: Vec<EntityId>,      // caught in a cycle
}

pub struct RunBand {
    pub title: String,                    // "Step 2", "And run the independent checks"
    pub role: Option<ProgramRole>,
    pub step: Option<u32>,                // Some(n) only for production steps
    pub programs: Vec<EntityId>,
}
```

Waves answer "what has no dependency on what", which is a question about the
graph. Bands answer "what happens, in what order", which is the question a
study lead asks — and a first wave holding the setup file, eleven macro
libraries, the driver and six analysis programs is not an answer to it. Bands
are cut by role first and ordered by dependency second.

Only production steps carry a number, because a step number means "this had to
wait for the one before it" and a QC program numbered in the same sequence
makes the number mean two things in one list.

**"Not part of the run" and "Order could not be worked out" are separate
bands.** An ad-hoc program is not in the run; a program caught in a dependency
cycle is — the driver calls it — and Klew simply cannot say when. One heading
over both would be a confident wrong answer where an honest blank is available.

---

## Metrics

```rust
pub struct EntityMetrics {
    pub loc: u32,
    pub effective_loc: u32,          // excluding comments and blanks
    pub comment_lines: u32,
    pub comment_ratio: f32,
    pub cyclomatic_complexity: u32,
    pub max_nesting_depth: u32,
    pub macro_param_count: Option<u32>,
    pub hardcoded_literals: u32,
    pub fan_in: u32,
    pub fan_out: u32,
    pub unresolvable_ref_count: u32,
    pub last_modified: Option<i64>,     // unix timestamp
    pub risk: RiskScore,
}

pub struct RiskScore {
    pub total: f32,                      // 0.0 – 100.0
    pub components: Vec<RiskComponent>,  // always populated — see D009
}

pub struct RiskComponent {
    pub name: String,        // "complexity", "fan_in", "documentation", ...
    pub raw_value: f32,
    pub normalized: f32,
    pub weight: f32,
    pub contribution: f32,
}
```

`components` is never empty and never omitted from output. A score without its breakdown violates D009.

---

## Findings

```rust
pub enum Severity { Info, Low, Medium, High, Critical }

pub enum FindingCategory {
    Maintainability,
    Risk,
    Efficiency,
    Traceability,
    Documentation,
}

pub enum FindingKind { Problem, Limitation }
pub enum ReviewStatus { Open, InReview, Closed }

pub struct Finding {
    pub id: FindingId,
    pub rule: RuleId,
    pub kind: FindingKind,       // a defect, or a limit of the analysis
    pub review: Option<Review>,  // status, reason, who, date — from the workbook
    pub key: String,             // stable across runs; excludes the line number
    pub severity: Severity,
    pub category: FindingCategory,
    pub title: String,           // short, template-generated
    pub detail: String,          // longer, template-generated from evidence
    pub remedy: Option<String>,  // what to do; None only where there is nothing
    pub locations: Vec<SourceSpan>,
    pub instances: Vec<FindingInstance>,  // the occurrences a card stands for
    pub summary: Option<String>,          // one conclusion across them
    pub entities: Vec<EntityId>,
    pub evidence: Evidence,      // structured, machine-readable
    pub snippet: Option<String>, // omitted under --no-snippets
}

pub struct FindingInstance {
    pub at: SourceSpan,
    pub label: String,
    pub key: String,             // each occurrence is reviewed on its own (D048)
    pub review: Option<Review>,
}
```

**`kind` separates a defect from a limit of the analysis** (D013). "This macro
is never called" is a problem; "this name is built at run time so I could not
follow it" is not a defect in anybody's code. Presenting the two the same way
is what made the first report read as noise.

**`key` deliberately excludes the line number.** Adding a comment at the top of
a program shifts every line below it, and a key built on line numbers would
report the whole file as newly broken on the most ordinary edit there is.

**An aggregated card's `detail` describes the class, never one occurrence**
(D035). What varies between occurrences belongs on the instance label — a card
standing for fourteen things cannot quote a count taken from one of them.

**No `estimated_cost_hours`** (D019). Klew cannot know what a fix costs in a
given organisation, and a fabricated hour figure is the fastest way to lose a
reader's trust in every other number on the page.

`evidence` is a structured enum per rule, not free text. This matters: it keeps `detail` reproducible, and it means anything downstream can reason about findings without parsing English.

```rust
pub enum Evidence {
    DeadMacro { name: String, defined_at: SourceSpan },
    Duplication { clone_group: u32, token_count: u32, occurrences: u32 },
    SinglePointOfFailure { dependents: Vec<EntityId>, fan_in: u32 },
    UnresolvableReference { raw_text: String, reason: UnresolvableReason },
    CircularDependency { cycle: Vec<EntityId> },
    ComplexityHotspot { complexity: u32, comment_ratio: f32 },
    RedundantSort { dataset: EntityId, first: SourceSpan, second: SourceSpan },
    // ... one variant per rule
}
```

---

## What a run left behind

```rust
pub enum ArtifactKind { Log, Listing, Output }

pub struct RunArtifact {
    pub path: String,              // project-relative, forward slashes
    pub kind: ArtifactKind,
    pub program: Option<String>,   // matched on file stem
    pub bytes: u64,
    pub modified: Option<i64>,
}
```

Names and sizes only — nothing here is opened except logs, which have their own
scan. A name and a size are enough to answer "does this program have a log",
which is the question a validation lead asks first (D038).

`program` is `None` where no program has that name. For a log that *is* the
finding; for an output it is the normal state, because an output is named for
the table it holds and never for the program that built it. That asymmetry is
why RUN003 reads logs only.

`bytes` exists for one reason: zero. A file that is present and holds nothing
passes every check that the file exists, which is the shape a step leaves when
it dies before writing.

---

## Diagnostics

```rust
pub struct ParseDiagnostic {
    pub file: FileId,
    pub span: Option<SourceSpan>,
    pub kind: DiagnosticKind,
    pub message: String,
}

pub enum DiagnosticKind {
    UnexpectedToken,
    UnterminatedString,
    UnterminatedComment,
    MissingStepTerminator,
    EncodingFallback,     // file wasn't valid UTF-8, decoded as Latin-1
    UnreadableFile,
    RecursionLimitReached,
    UnknownConstruct,
}
```

Diagnostics are output, not errors. They tell the user how much of their project Klew actually understood — which is itself useful information about the codebase.

---

## The root

```rust
pub struct AuditResult {
    pub schema_version: String,      // semver — see D005
    pub klew_version: String,
    pub generated_at: i64,           // unix seconds, UTC
    pub duration_ms: u64,
    pub platform: String,            // "windows x86_64"
    pub project: ProjectMeta,
    pub files: Vec<FileEntry>,
    pub entities: Vec<Entity>,
    pub edges: Vec<Edge>,
    pub findings: Vec<Finding>,
    pub metrics: ProjectMetrics,
    pub run_order: RunOrder,
    pub deliverables: Vec<Deliverable>,
    pub qc_coverage: Vec<QcCoverage>,
    pub impact: Vec<Impact>,         // forward reachability, precomputed
    pub checks: Vec<CheckSummary>,   // every check, including the ones that found nothing
    pub logs: Vec<LogSummary>,       // empty unless --logs was given
    pub artifacts: Vec<RunArtifact>, // logs, listings and outputs on disk
    pub clones: Vec<CloneGroup>,     // exact copies; DUP001 also finds renamed ones
    pub comparisons: Vec<Comparison>,       // every PROC COMPARE and its options
    pub independence: Vec<Independence>,    // how alike each QC program and its target are
    pub reviews_unmatched: Vec<ReviewEntry>, // decisions that matched nothing this run
    pub diagnostics: Vec<ParseDiagnostic>,
    pub config: ConfigSnapshot,      // weights and thresholds actually used
}

pub struct ProjectMeta {
    pub root: String,
    pub name: String,
    pub file_count: u32,
    pub scanned_at: i64,
    pub code_identity: String,       // one value for the exact code that was read
    pub hash_algorithm: String,      // detects change; not a tamper-proof seal
}

pub struct FileEntry {
    pub id: FileId,
    pub path: String,                // relative, forward slashes
    pub content_hash: String,
    pub source: Option<String>,      // None under --no-snippets
}

pub struct ProjectMetrics {
    pub total_loc: u32,
    pub program_count: u32,
    pub macro_count: u32,
    pub permanent_dataset_count: u32,
    pub work_dataset_count: u32,
    pub resolution_coverage: f32,    // share of references that are Literal or ResolvedMacroVar
    pub step_census: BTreeMap<String, u32>,   // "DATA", "PROC SQL", …
}
```

**No `avg_complexity`** (D028). It averaged programs and macros into one
figure that described neither population — 13.5 and 2.3 giving 6.76 — and was
never displayed. Per-entity complexity is where the meaning is, and the rules
threshold on that.

**No cost estimate** (D019). Klew cannot know what a fix costs in a given
organisation, and a fabricated hour figure is the fastest way to lose a
reader's trust in every other number on the page.

`config` is embedded deliberately: a report must be reproducible and self-explanatory six months later, including which weights produced its scores.

**`source` puts study code inside the report.** `--no-snippets` leaves it out.

`resolution_coverage` is a headline metric — "Klew could verify 87% of dataset references in this project" tells a reviewer immediately how much to trust the lineage.

---

## What the study produces

These answer the questions a lead opens the report with, and they live in
`audit.json` rather than only in the viewer because `audit.json` is the
contract: a validation document or the next tool along should be able to read
"which outputs trace cleanly to raw" without re-implementing the traversal.

```rust
pub struct Deliverable {
    pub output: EntityId,            // an Output, or a terminal dataset
    pub programs: Vec<EntityId>,
    pub chain: Vec<ChainLink>,       // milestones only, ordered, nearest first
    pub steps: Vec<ChainStep>,       // inputs → program → output, source first
    pub worst_resolution: Resolution,
    pub traceable: bool,
    pub break_point: Option<SourceSpan>,   // where the chain stops, if it does
}

pub struct ChainStep {
    pub inputs: Vec<EntityId>,
    pub program: EntityId,
    pub output: EntityId,
    pub broken: Option<BreakReason>, // the raw text, the place, and why
}

pub struct ChainLink {
    pub entity: EntityId,
    pub stage: Option<DataStage>,
    pub via_program: EntityId,
    pub depth: u32,                  // steps back; several links may share one
}

// programs that compare this dataset with a rebuild of their own (D058)
pub struct QcCoverage { pub dataset: EntityId, pub qc_programs: Vec<EntityId> }

pub struct Impact {
    pub entity: EntityId,
    pub downstream_programs: Vec<EntityId>,
    pub downstream_outputs: Vec<EntityId>,
    pub downstream_datasets: Vec<EntityId>,
}
```

**`chain` holds milestones only** — permanent-library datasets and the
terminal output. `WORK` intermediates are walked *through* and never listed:
the question is "where did these numbers come from", and a list containing
every scratch dataset cannot be read aloud in a meeting, which is the test it
has to pass.

**`depth` is explicit rather than positional** because one step can have
several sources — `SDTM.LB` comes from `RAW.LABS` *and* `REF.LAB_UNITS` — and
they belong on one line.

**`traceable` is about the data, not the filename** (D034). An output called
`"&study_root/tfl/t_ae.rtf"` has a name Klew cannot fully predict and may have
a chain that is literal end to end. Counting the filename here marked the
exemplary fixture's only deliverable untraceable, which was Klew penalising
the one-configurable-root pattern its own HARD001 remedy recommends.

---

## Checks and logs

```rust
pub struct CheckSummary {
    pub rule: RuleId,
    pub name: String,                // what the check is called on screen
    pub looks_for: String,
    pub family: String,              // "GPP", "SAFE", "QC" — the letters before the number
    pub category: FindingCategory,
    pub severity: Severity,
    pub instances: u32,              // occurrences, not cards
    pub ran: bool,                   // false is neither a pass nor a fail
    pub skipped_because: Option<String>,   // what the study lacks, or "switched off"
    pub unmatched_ignores: Vec<String>,    // suppressions that matched nothing
}

pub struct LogSummary {
    pub path: String,
    pub program: Option<String>,     // matched by file stem
    pub errors: u32,
    pub warnings: u32,
    pub notes: u32,
    pub entries: Vec<LogEntry>,
    pub unreadable: bool,            // existed and could not be read
    pub modified: Option<i64>,
}

pub struct LogEntry {
    pub level: LogLevel,             // what the line means, not what SAS called it
    pub line: u32,
    pub what: String,
    pub text: String,
}

pub enum LogLevel { Note, Warning, Error }
```

**Every check appears in `checks`, including the ones that found nothing.**
Without that, "21 of 41 checks passed" is a percentage with an invisible
denominator, which is exactly the kind of number a lead is right to distrust.
`instances` counts occurrences rather than cards so the pass rate does not
move when the report changes how it groups things.

**`logs` empty means no logs were given.** It never means a clean run. The
report shows that dimension as unmeasured rather than as a pass.

---

## Versioning rules

The current version is **0.6.0**. While the major version is 0, a minor bump may
be breaking.

- Adding an optional field or an enum variant → minor bump (consumers must
  tolerate variants they do not know)
- Removing or renaming a field, changing a type or its meaning → breaking: bump,
  and add a `DECISIONS.md` entry
- The viewer refuses a version it does not understand rather than misrendering it
