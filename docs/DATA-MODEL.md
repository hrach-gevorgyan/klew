# DATA MODEL

The contents of `klew-model`. This is the contract every other crate codes against and the shape of `audit.json`. Define it first; change it deliberately.

---

## Identifiers

```rust
pub struct FileId(pub u32);
pub struct EntityId(pub u32);
pub struct FindingId(pub u32);
pub struct RuleId(pub &'static str);   // stable string, e.g. "DUP001"
```

Numeric IDs for graph efficiency. A `FileRegistry` maps `FileId` to relative path — paths appear once in the output, not on every span.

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
    Program,          // a .sas or .R file
    Macro,            // %macro definition
    RFunction,
    Dataset,          // logical dataset, keyed LIB.NAME
    Library,          // libref
    MacroVariable,
    Format,           // PROC FORMAT catalog entry
    ExternalFile,     // %include target outside project
}

pub struct Entity {
    pub id: EntityId,
    pub kind: EntityKind,
    pub name: String,          // normalized: uppercased for SAS, LIB.NAME for datasets
    pub raw_name: String,      // as written in source
    pub resolution: Resolution,
    pub defined_at: Option<SourceSpan>,   // None for datasets — they're referenced, not declared
    pub is_external: bool,     // outside the project boundary
    pub metrics: Option<EntityMetrics>,
}
```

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
}
```

`context` is what lets the report say "read at line 42, inside the PROC SORT at line 40" rather than just a line number.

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

pub struct Finding {
    pub id: FindingId,
    pub rule: RuleId,
    pub severity: Severity,
    pub category: FindingCategory,
    pub title: String,           // short, template-generated
    pub detail: String,          // longer, template-generated from evidence
    pub locations: Vec<SourceSpan>,
    pub entities: Vec<EntityId>,
    pub evidence: Evidence,      // structured, machine-readable
    pub estimated_cost_hours: Option<f32>,
    pub snippet: Option<String>, // omitted under --no-snippets
}
```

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
    pub generated_at: i64,
    pub project: ProjectMeta,
    pub files: Vec<FileEntry>,       // FileId → path
    pub entities: Vec<Entity>,
    pub edges: Vec<Edge>,
    pub findings: Vec<Finding>,
    pub metrics: ProjectMetrics,
    pub diagnostics: Vec<ParseDiagnostic>,
    pub config: ConfigSnapshot,      // weights and thresholds actually used
}

pub struct ProjectMeta {
    pub root: String,
    pub name: String,
    pub file_count: u32,
    pub scanned_at: i64,
}

pub struct ProjectMetrics {
    pub total_loc: u32,
    pub program_count: u32,
    pub macro_count: u32,
    pub dataset_count: u32,
    pub findings_by_severity: BTreeMap<Severity, u32>,
    pub findings_by_category: BTreeMap<FindingCategory, u32>,
    pub avg_complexity: f32,
    pub duplication_ratio: f32,
    pub resolution_coverage: f32,    // share of references that are Literal or ResolvedMacroVar
    pub total_estimated_cost_hours: Option<f32>,
}
```

`config` is embedded deliberately: a report must be reproducible and self-explanatory six months later, including which weights produced its scores.

`resolution_coverage` is a headline metric — "Klew could verify 87% of dataset references in this project" tells a reviewer immediately how much to trust the lineage.

---

## Versioning rules

- Adding an optional field → minor bump
- Adding an enum variant → minor bump (consumers must handle unknown variants gracefully)
- Removing or renaming a field, changing a type, changing semantics → major bump plus a `DECISIONS.md` entry
- The viewer must check `schema_version` and refuse to render an incompatible major version rather than misrendering
