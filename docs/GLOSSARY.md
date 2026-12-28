# GLOSSARY

Shared vocabulary. Code, documentation, CLI output, and reports must all use these terms with these meanings. Inconsistent naming between the graph model and the user-facing report is a common failure and is hard to fix later.

---

## Klew concepts

**Entity** — any named thing Klew tracks: a program, macro, dataset, library reference, macro variable, format, output or external file. A node in the graph.

**Edge** — a directed relationship between entities: calls, includes, reads, writes, defines. Carries its own source location and resolution level.

**Fact** — a piece of information extracted from source by the parser (e.g. "this data step writes `WORK.ADSL`"). Facts are raw extraction output, before graph assembly.

**Finding** — a reported issue with a rule ID, severity, category, evidence, and one or more source locations. What the user actually reads.

**Rule** — the logic that produces findings of one type. Has a stable ID (`DUP001`), a category, and documented severity criteria.

**Resolution** — how confidently a name was determined. One of: `Literal`, `ResolvedMacroVar`, `PartiallyResolved`, `Unresolvable`. Attached to every entity and edge.

**SourceSpan** — file, line range, and column range identifying exactly where something is in the source.

**Diagnostic** — a parser problem (unexpected token, unreadable file, encoding failure). Distinct from a finding: a diagnostic is Klew failing to understand something; a finding is Klew reporting something about the code.

**Lineage** — the chain of programs and datasets connecting a raw source to a final deliverable. Traced backward (where did this come from) or forward (what depends on this).

**Fan-in** — how many entities depend on this one. High fan-in on a macro means many programs break if it changes.

**Fan-out** — how many entities this one depends on.

**Clone group** — a set of code blocks detected as duplicates of one another.

**Risk score** — a computed, explainable composite of complexity, fan-in, documentation, duplication, staleness, and unresolved references. Always displayed with its component breakdown.

**Project** — the directory tree Klew is pointed at. Defines the boundary: references outside it are "external" and reported as such.

**Role** — what a program is for: setup, macro library, driver, production, QC, output, ad hoc, or unclassified.

**Band** — one named group in the run order, such as "Step 2" or "And run the independent checks".

**Review** — the decision a person recorded about a finding: open, in review or closed, with a reason, a name and a date.

**Audit** — one complete run of Klew over a project, producing an `AuditResult`.

**AuditResult** — the full output structure: entities, edges, findings, metrics, diagnostics, project metadata, schema version. Serialized as `audit.json`.

---

## SAS concepts

**Data step** — `data ... ; ... run;`. Reads and writes datasets row by row.

**Proc step** — `proc NAME ...; ... run;` or `quit;`. A built-in procedure.

**Macro** — `%macro NAME(params); ... %mend;`. A text-generating template, not a function. Expands to SAS code before execution.

**Macro variable** — `&name`. Text substitution. Resolves inside double quotes, not single quotes.

**Macro facility** — the preprocessing layer (`%macro`, `%let`, `%if`, `%do`, `&var`) that generates Base SAS code. The reason static analysis of SAS is hard.

**Libref** — a library reference (`libname raw "/path";`). Datasets are addressed as `LIBREF.NAME`. `WORK` is the temporary default.

**`%include`** — textual inclusion of another file. Creates cross-file dependencies that are not visible from the file itself.

**Datalines / cards** — inline raw data following a data step. Must not be tokenized as code.

**PROC SQL** — SQL inside SAS. Requires its own light parsing for `FROM`/`JOIN` sources and `CREATE TABLE` targets.

**`call symput`** — writes a macro variable at runtime. Statically unresolvable by design; a guaranteed `Unresolvable`.

---

## Clinical / CDISC concepts

**CDISC** — the standards body defining clinical data formats.

**SDTM** — Study Data Tabulation Model. Standardized representation of collected data.

**ADaM** — Analysis Data Model. Analysis-ready datasets derived from SDTM.

**ADSL** — Subject-Level Analysis Dataset. The core ADaM dataset; almost every other ADaM dataset depends on it. In graph terms, the highest-fan-in dataset in a typical study.

**TLF** — Tables, Listings, and Figures. The final study deliverables.

**define.xml** — machine-readable metadata describing datasets and derivations for submission.

**P21 / Pinnacle 21** — the industry-standard tool validating data deliverables against CDISC rules. Klew's complement, not competitor.

**USUBJID** — Unique Subject Identifier. The near-universal join key; a merge on `USUBJID` is a recognizable pattern.

**Double programming** — two programmers independently implement the same output and compare, as a QC method.

**Sponsor** — the company running the trial.

**CRO** — Contract Research Organization; performs trial work on behalf of sponsors.

---

## Terminology rules

- Use **finding**, not "issue," "error," or "violation", when naming one result. The report's worklist is called *Issues & fixes* because that is the question it answers
- Use **diagnostic** only for parser failures, never for findings
- Use **entity** and **edge** in code and technical docs; the report may say "program," "macro," "dataset" for readability
- Use **resolution**, never "confidence" — confidence implies a probability, resolution is a discrete category
- Use **project**, not "codebase" or "repository," when referring to the analysed directory
- Never use "score" without showing components
