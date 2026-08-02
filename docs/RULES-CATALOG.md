# RULES CATALOG

Every finding Klew can produce. Rule IDs are permanent — once published, an ID never changes meaning, because users will filter and suppress by ID.

**Categories:** Maintainability, Risk, Efficiency, Traceability, Documentation

---

## Traceability

### TRACE001 — Unresolvable dataset reference
**Severity:** High
**Detects:** A dataset name that could not be statically resolved, so lineage through it cannot be verified.
**Evidence:** raw text, `UnresolvableReason`, span
**Why it matters:** This is the finding that most directly serves an audit. If a regulator asks how a deliverable was derived and part of the chain is dynamic, that gap should be known in advance, not discovered during inspection.
**Detail template:** `Dataset reference "{raw_text}" at {file}:{line} could not be resolved ({reason}). Lineage through this reference cannot be verified.`

### TRACE002 — Include outside project boundary
**Severity:** Medium
**Detects:** `%include` resolving to a path outside the scanned root.
**Why it matters:** The study depends on code that isn't versioned or reviewed with it. A shared corporate macro library changing underneath a locked study is a real reproducibility risk.

### TRACE003 — Call to undefined macro
**Severity:** Medium
**Detects:** `%name(...)` where `name` is not defined anywhere in the project.
**Note:** Distinguish from SAS built-in macro functions (`%sysfunc`, `%eval`, `%upcase`, `%str`, `%nrstr`, `%scan`, `%substr`, `%index`, `%length`, `%sysevalf`, `%symexist`) — maintain a built-in list and exclude them.

### TRACE004 — Dataset read but never written in project
**Severity:** Info
**Detects:** A dataset consumed but never produced inside the project.
**Why it matters:** Usually legitimate (raw data from outside), but it marks the project's true input boundary — which is worth stating explicitly in a lineage report.

---

## Risk

### RISK001 — Single point of failure
**Severity:** High (scales with fan-in)
**Detects:** A macro or dataset with fan-in above threshold (default 10).
**Evidence:** dependent entity list, fan-in count
**Why it matters:** The clearest translation of engineering structure into business risk. "If this one macro is wrong, 23 programs produce wrong output."
**Threshold:** configurable; note that ADSL will legitimately have very high fan-in in every study — consider a dataset-specific threshold or an allowlist so the rule doesn't cry wolf.

### RISK002 — Complexity hotspot
**Severity:** Medium–High
**Detects:** Cyclomatic complexity above threshold (default 20) combined with comment ratio below threshold (default 0.05).
**Why it matters:** Complex and undocumented together is the combination that makes code unmaintainable and unhandoverable. Either alone is usually fine.

### RISK003 — Circular dependency
**Severity:** High
**Detects:** A strongly connected component of size > 1 in the call or include graph.
**Evidence:** the cycle as an ordered entity list
**Why it matters:** Makes execution order undefined and refactoring hazardous.

### RISK004 — Bus factor risk
**Severity:** Medium
**Detects:** High complexity + no documentation + not modified in over N months (default 12).
**Requires:** file mtime, optionally git.
**Note:** Never attribute to an author. Per D010 this reports on the *program*, not the person. The finding says "this program is complex, undocumented, and untouched," never "X wrote this."

### RISK005 — Unparseable program
**Severity:** Medium
**Detects:** A file that produced parse diagnostics severe enough that facts could not be reliably extracted.
**Why it matters:** Honest reporting of Klew's own coverage. A user must know which parts of their project weren't analysed.

---

## Maintainability

### DUP001 — Duplicated code block
**Severity:** Medium–High (scales with size × occurrences)
**Detects:** Normalized token sequences of ≥ N tokens (default 50) appearing in more than one location.
**Evidence:** clone group ID, token count, all occurrence spans
**Cost formula:** `duplicated_lines × (occurrences - 1) × maintenance_factor` (default 0.05 hours/line)
**Tuning note:** clinical SAS has heavy boilerplate headers. Normalization must strip comments, and the threshold needs calibration against real fixtures or this rule will produce nothing but noise.

### DEAD001 — Macro defined but never called
**Severity:** Low–Medium (scales with size)
**Detects:** A macro definition with zero incoming `Calls` edges.
**Caveat:** may be called dynamically or from outside the project. Detail text should acknowledge this rather than asserting it's certainly dead.

### DEAD002 — Dataset written but never read
**Severity:** Low
**Detects:** A dataset with `Writes` edges but no `Reads` edges.
**Caveat:** may be a final deliverable. Consider allowing a config pattern for known output datasets to suppress false positives.

### DEAD003 — Macro variable assigned but never used
**Severity:** Info

### HARD001 — Hardcoded path
**Severity:** Medium
**Detects:** Absolute filesystem paths in `libname`, `filename`, or `%include` (`C:\`, `/home/`, `\\server\`).
**Why it matters:** The single most common reason a study won't run on another machine, which directly impairs reproducibility.

### HARD002 — Hardcoded threshold in derivation logic
**Severity:** Low
**Detects:** Numeric literals in conditional expressions where a macro variable would be expected.
**Note:** High false-positive risk. Ship disabled by default, or restrict to a narrow, well-tested pattern set.

### MAINT001 — Excessive macro parameters
**Severity:** Low
**Detects:** Macro with more than N parameters (default 10).

### MAINT002 — Deep nesting
**Severity:** Low–Medium
**Detects:** Nesting depth above threshold (default 5).

---

## Efficiency

### EFF001 — Redundant sort
**Severity:** Low–Medium
**Detects:** The same dataset sorted twice by the same BY variables with no intervening write.
**Evidence:** dataset, both spans
**Why it matters:** Sorting is often the dominant cost in clinical SAS runtimes; this is a concrete, defensible saving.

### EFF002 — Repeated reads of the same dataset
**Severity:** Low
**Detects:** The same dataset read multiple times within one program where a single pass could suffice.
**Note:** Heuristic, easily wrong. Phrase the detail text as a suggestion for review, not a defect.

### EFF003 — Full dataset read where subsetting is possible
**Severity:** Info
**Detects:** A `set` followed immediately by an `if` subsetting condition that could have been a `where=` dataset option.

---

## Documentation

### DOC001 — Missing program header
**Severity:** Low
**Detects:** A program file with no comment block in its first N lines (default 20).

### DOC002 — Undocumented macro
**Severity:** Low
**Detects:** A macro definition with no preceding or leading comment.

### DOC003 — Low comment ratio
**Severity:** Info
**Detects:** Comment ratio below threshold on a program above a minimum size.

---

## Design rules for all findings

1. **Deterministic text.** `detail` is generated from a template over structured `evidence`. Never free prose, never AI-generated. The same input always produces the same string.
2. **Always locatable.** Every finding has at least one `SourceSpan`.
3. **Acknowledge uncertainty.** Where a rule is heuristic (DEAD001, EFF002, HARD002), the text says so. Overclaiming destroys trust faster than missing a finding.
4. **No individual attribution.** Per D010 — findings describe code, never people.
5. **Suppressible.** Every rule can be disabled or have its severity overridden in `klew.toml`. Users know their codebase better than the defaults do.
6. **Conservative cost estimates.** Where `estimated_cost_hours` is produced, err low. An inflated number gets the whole tool dismissed.

## Configuration

```toml
[rules]
disabled = ["HARD002", "EFF002"]

[rules.DUP001]
min_tokens = 50
severity_override = "high"

[rules.RISK001]
fan_in_threshold = 10
ignore_entities = ["WORK.ADSL"]

[cost]
hourly_rate = 75
maintenance_factor = 0.05
```

## Adding a rule

1. Assign the next ID in its category — never reuse
2. Add an `Evidence` variant in `klew-model`
3. Implement `Rule` in `klew-findings`
4. Add a fixture that triggers it and one that nearly-but-doesn't
5. Document it here before merging
