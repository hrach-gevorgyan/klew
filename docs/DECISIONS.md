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

## D013 — A finding says what to do, and says whether it is a defect at all
**Status:** accepted
**Date:** 2026-08-03
**Schema:** 0.1.0 → 0.2.0

**Context:** The first end-to-end report was reviewed by a working programmer
and was not usable. The specific failures are worth recording, because each is
a design error and not a presentation detail:

- Every finding stated a fact and stopped. "Circular dependency between 2
  entities" names what was found without saying why it matters here or what to
  do, so acting on it required opening the code and reconstructing Klew's
  reasoning. Doing that for every finding is more work than not running Klew.
- Things Klew *could not determine* were presented as defects, with severities,
  in the same list as things that were actually wrong. TRACE001 was High. On
  the messy fixture, 18 of 55 findings were of this kind, so the majority of
  the list was noise wearing the same badge as the signal. The reasonable
  reader response is to distrust the whole list.
- The report exposed Klew's internal vocabulary — entities, resolution, fan-in,
  coverage, Cx, Cmt. These are the tool's model of the world, not the
  programmer's.

**Decision:** Three changes, all of them contract-level rather than cosmetic.

1. `Finding` gains `remedy: Option<String>`. It is template-generated like
   `detail`. For a `Problem` it says what to do; a `Problem` that cannot say
   what to do is a rule that needs rethinking, not a finding that needs a
   blank field.
2. `Finding` gains `kind: FindingKind` — `Problem` or `Limitation`. A
   limitation is something Klew could not follow. It carries no severity badge
   in the report and is listed in its own section. TRACE001, TRACE004 and
   RISK005 are limitations; they were never defects.
3. Finding text is written for the person who owns the code. Rule ids remain,
   as a filter and as a stable handle for configuration, but they are no
   longer the organising principle of the report.

Both new fields carry `#[serde(default)]`, so a 0.1.0 report still
deserializes. The major version is unchanged and the viewer still accepts it.

**Consequences:** The messy fixture went from "55 findings" to "37 things to
fix" plus 18 separately-stated gaps, and the clean fixture from 2 findings to
0 problems — a false-positive control that now reads as clean rather than as
merely quiet. Snapshots cover `remedy` and `kind`, so weakening a remedy back
into a restatement of the problem shows up as a reviewable diff.

The cost is that every new rule now owes a remedy, and remedies are harder to
write than descriptions: they require knowing what a clinical programmer would
actually do about the thing. That cost is the point — a rule whose author
cannot say what to do about it has not established that it is worth reporting.

Rejected: dropping the limitations entirely, which would make the cleanest
report but would discard the "lineage cannot be verified here" evidence that
CONSTRAINTS C6 treats as Klew's most valuable output for an auditor. Also
rejected: keeping them as findings at Info severity, which leaves them
outnumbering the real problems in the same list and does not fix the reading
problem at all.

---

## D014 — The graph is the product, not an illustration
**Status:** accepted
**Date:** 2026-08-03
**Schema:** 0.2.0 (folded in — 0.2.0 is not yet released)

**Context:** Reviewed by someone in the target role — a lead statistical
programmer six weeks from database lock — the report was a code-hygiene
linter. Every finding was about style: hardcoded paths, missing headers,
duplication. Useful, but nothing in it would catch a wrong number, and nothing
in it answered a question a lead actually has.

The damning part was that the expensive asset was already built and unused.
`lineage_forward`, `lineage_backward` and `topological_order` had existed in
klew-graph since Phase 4 and the report used none of them — the DAG appeared
once, as a picture on a tab, which cannot be pasted into a validation document
or a change-control form.

The questions that matter to the four audiences named in the project's goal
are almost all single traversals of that graph:

- *"Spec change on ADSL — what breaks, and what do I re-run?"* (lead)
- *"Prove where Table 14.1.1 came from."* (statistician, and every auditor)
- *"What does this study take as given?"* (data manager)

**Decision:** Expose the graph as the answer to those questions.

`ProjectGraph::program_run_order` is new, returning waves rather than a flat
list: programs within a wave have no dependency on each other, so the answer
maps onto a real schedule. It is cycle-tolerant by construction —
`topological_order` returns `None` if anything at all is circular, and real
studies are circular often enough that using it would blank the view exactly
when it is most needed. Programs in a cycle go to `undetermined`; everything
else keeps its order. The invariant, tested: every program appears exactly
once across `waves` and `undetermined`, because this is a re-run list and a
silently missing program is the worst failure it can have.

`AuditResult` carries `run_order`. The viewer gains impact, provenance and
input-inventory views, each rendering as a selectable plain-text block —
because the artifacts these feed are Word documents, not screenshots.

**Consequences:** The report now answers "what do I re-run" in the form the
question is asked. On the messy fixture, changing `ADAM.ADSL` correctly yields
three steps — rebuild ADSL, then the four ADaM datasets and the QC program,
then the TLFs.

The forward/backward walk now exists twice: `ProjectGraph::trace` in Rust and
`walkLineage` in the viewer. That is a real duplication risk and both carry a
comment saying so. It was accepted because storing per-entity impact in
`audit.json` is O(V·E) and would dominate the file, and because the walk is
fifteen lines. If a third copy is ever wanted, precompute instead.

Not addressed here, and the larger gap: none of Klew's rules yet catch a wrong
*number*. `MERGE` without `in=`, cross-program `WORK` dependencies, hardcoded
subject IDs, and derived outputs with no QC counterpart are what would make
this a clinical tool rather than a generic linter, and they need new fact
extraction in klew-sas. That is the next phase. QC-counterpart detection is to
support folder convention, filename pattern, and `PROC COMPARE` presence, all
configurable, and to stay silent unless configured.

---

## D015 — Klew is a process, not a scan
**Status:** accepted
**Date:** 2026-08-03
**Schema:** 0.2.0 (folded in — 0.2.0 is not yet released)

**Context:** Simulating a week as a lead statistical programmer surfaced three
failures that no amount of better finding text would fix, because they are
about the tool's shape rather than its output:

- **Nothing could be accepted.** Told that `DICT.MEDDRA_MAP` is a study input,
  a lead knows. There was no way to say so. Every static analysis tool that
  survives contact with a real team has "we know, it's fine, here's why";
  without it Klew nags, and by the third run its real findings are ignored
  along with the rest.
- **Nothing was remembered.** Fix six things, re-run, and the report looks the
  same. A snapshot with no trend answers "how are we doing?" with silence, so
  there is no reason to open it twice.
- **Nothing proved what code it described.** `ProjectMeta` was `{root, name,
  file_count, scanned_at}`. Handed to an inspector, the first question — "how
  do I know this describes the locked version?" — had no answer, which makes
  the document decorative rather than evidence.

**Decision:**

`klew-baseline.toml`, checked in beside the study. `reason`, `who` and `date`
are mandatory; an entry missing any of them fails the run rather than being
accepted with a blank rationale, because an unexplained waiver is precisely
what the file exists to prevent. A malformed baseline is fatal for the same
reason — silently ignoring it would report findings the team believes they
have accepted.

**Accepted findings stay in the report**, marked, never hidden. A tool that
drops findings on request cannot be audit evidence, and the waived set is as
interesting to a reviewer as the fixed set. They are excluded from the "things
to fix" count but not from the document.

Findings gain a `key` — `rule|file|title`, deliberately excluding the line
number. A key including the line would report an entire file as newly broken
whenever a comment is added at the top, which is both the commonest edit there
is and the exact remedy `DOC001` asks for.

`--compare <previous audit.json>` marks findings New or Persisting and lists
what is gone. Comparison across a schema major is refused rather than
attempted, and the version is read before deserialization so the user gets
"these cannot be compared" instead of a serde error.

Per-file content hashes and a project `code_identity`, with the algorithm named
in the report. It is FNV-1a: it detects change, including deliberate change,
but it is not a cryptographic seal and the report says so in those words.
Overclaiming here would be worse than claiming nothing. Upgrading to SHA-256
means a dependency, which is the project owner's call.

**Consequences:** The intended workflow now runs end to end and was exercised
before this was written: run, fix one finding, accept another with a reason,
re-run with `--compare` — 37 things to fix became 35, with 2 fixed, 0 new, 1
accepted, and a changed code identity.

Counts shown beside "things to fix" are computed from open problems in the
viewer rather than from `new_count` / `persisting_count` in the JSON, which
include limitations and accepted items. Those are the right numbers for a
machine and the wrong ones next to that headline: a reader who cannot
reconcile two numbers on one page stops trusting both.

---

## D016 — A byte order mark silently destroyed macro resolution
**Status:** accepted
**Date:** 2026-08-03

**Context:** Found by running the D015 workflow rather than by testing: the
simulation added a header comment to a macro file — the fix `DOC001` asks for —
re-ran, and Klew reported three *new* findings including `%CHECK_DUP is called
but never defined here`, for a macro defined on line 1 of the file it was
looking at.

The editor had rewritten the file with a UTF-8 byte order mark. Nothing in the
lexer handled one, so its bytes fell through to the `Unknown` arm, which clears
`at_statement_start`. The `%macro` was then not at a statement boundary, the
definition was not recorded, its parameters never bound, and every dataset name
in its body degraded to unresolvable.

This is the failure mode `CLAUDE.md` calls the most dangerous in the project: a
confidently wrong lineage graph, with a false finding on top, from a file that
looks completely ordinary. Windows SAS editors write byte order marks
routinely, so this would have hit real studies immediately — and worst on the
well-documented files, since adding a header is what triggers the rewrite.

**Decision:** A UTF-8 byte order mark at offset 0 is lexed as `Whitespace`.
Trivia, not skipped: tokens must still tile the source byte for byte, and
deleting the mark would break that invariant and every span after it. Only a
*leading* mark is treated this way; one in the middle of a file is real
corruption and stays visible as a `Word`.

**Consequences:** Re-running the same simulation gives 0 new findings, 2 fixed
— the two the header genuinely resolved. Five lexer regression tests and two
parser-level tests, the latter asserting that a macro definition and a data
step yield identical facts with and without the mark.

The lesson is about method: this class of bug is invisible to unit tests
written against hand-authored fixtures, because no one hand-authors a byte
order mark. It took using the tool the way a user would. Worth repeating
before the v1.0 gate — deliberately round-trip fixtures through a Windows
editor and re-run.

---

## D017 — Deliverables are entities; lineage ends at the table, not the scratch dataset
**Status:** accepted
**Date:** 2026-08-03
**Schema:** 0.2.0 (folded in — 0.2.0 is not yet released)

**Context:** `11_tlf_ae_summary.sas` ends with `%export_rtf(ds=work.ae_table,
file=t_ae_summary, ...)`. Klew modelled `WORK.AE_TABLE` — a throwaway — as a
graph node, and `t_ae_summary`, the thing the program exists to produce, did
not exist in its world at all.

So the right-hand edge of every lineage picture was scratch datasets. "What
does `SDTM.DM` feed?" answered with `WORK.AE_COUNTS`, which is true and
useless: nobody asks that question about a work dataset. A study's purpose is
its tables, listings and figures, and Klew could not see one.

**Decision:** `EntityKind::Output`, produced by a new `Fact::ProducesOutput`,
joined to its program by an ordinary `Writes` edge so every existing traversal
reaches it with no special case.

Detection splits on whether the construct means the same thing everywhere:

- **Recognised unprompted**: `ods <destination> file=` / `body=` for the
  destinations that write a shippable file, and `PROC EXPORT`'s `outfile=`.
  `ods listing` and `ods output` are excluded — the first writes no file, the
  second writes a dataset.
- **Configured, never guessed**: a study's own wrapper macro, via
  `[[outputs.macros]]` in `klew.toml`. Only a *named* argument is read.
  Inventing a deliverable from any macro with a `file=` argument would attach
  confident wrong names to real outputs, which is worse than missing them.

Identity is the file name without its directory, uppercased, so the same report
written to a development root and a production root is one deliverable rather
than two.

A partially resolved name keeps the part that *did* resolve, mirroring
`make_ref`. This is what makes the feature work at all on real code: in
`"&outpath.\&file..rtf"`, `&file` binds at the call site while `&outpath` comes
from a file outside the include closure, and using the raw text would name
every table in the study `&FILE..RTF` and collapse them into a single node.

Where nothing identifying survives, the node is **declined and diagnosed**
rather than created. A node called `.RTF` would be written by every such
program, inventing a convergence between deliverables that have nothing to do
with each other — the confidently-wrong-graph failure this project exists to
prevent. Declining is reported, so C4 holds.

**Consequences:** On the messy fixture Klew now finds four deliverables, three
of them through the wrapper macro, and can produce the chain from
`T_AE_SUMMARY.RTF` back to `RAW.AELOG` and `RAW.DEMOG` as copyable text
stamped with the code identity — which is the artifact a statistician needs for
a validation document and an auditor asks for by name.

Two consequences worth recording because they were caught by tests rather than
foreseen:

- `DEAD002` fired on every deliverable, since "written and never read" is the
  definition of an output. It is now restricted to datasets. The snapshot
  fixtures caught this immediately.
- The hand-authored golden graphs for `simple_study` and `clean_study` were
  missing the outputs. Each was verified against the SAS by hand before being
  added, per the rule that a golden expectation is never taken from Klew's own
  output.

Not done here: the driver-order check — comparing the `%include` order in
`15_run_all.sas` against the computed dependency order. Klew has both and a
mismatch produces wrong numbers on a clean run, so it remains the highest-value
rule not yet written.

---

## D018 — The driver is checked against the dependency order
**Status:** accepted
**Date:** 2026-08-03

**Context:** A driver's `%include` list is a hand-maintained execution order
sitting next to a dependency order Klew has been able to compute since D014,
and nothing compared them. Nobody reviews the driver — people review the
programs — so a mistake there survives review. Move one `%include` and the
study produces wrong numbers on a clean run.

**Decision:** Two rules.

**RISK006** — Critical, the only rule at that severity, because it is the only
thing Klew says that means the numbers being shipped may be wrong. It fires
where a driver runs a program that reads a dataset before the program that
creates it, and nothing earlier in the driver creates it. Four guards keep it
from firing on ordinary code: a reader that also writes the dataset is skipped
(Klew does not model statement order within a program well enough to judge);
an earlier writer settles the question regardless of later rebuilds; a dataset
no step creates is an external input; and it reports once per (reader,
dataset), so one misplaced program yields one finding rather than one per step
after it.

The detail text names the case that actually costs money — not the run that
fails, but the run that succeeds because a previous run left a copy of the
dataset behind, so the step uses stale data and the log says nothing.

**DEAD004** — Low. A program no driver reaches. The useful phrasing is "is a
deliverable quietly missing from the production run?". Low, not higher,
because a program can legitimately be run by hand and a `call execute` driver
generates its calls at run time where Klew cannot see them; the text says so
rather than asserting the program is dead. Silent when the study has no driver
at all, or every program would be reported.

**What makes a program a driver** turned out to be the whole difficulty. The
first definition — includes two or more programs — classified two ordinary
ADaM programs in `clean_study` as drivers, because in a well-structured study
every program includes a setup file and a macro library. Every other program
was then reported unreachable. The false-positive control caught it on the
first run.

The definition that works adds: **and creates no data of its own.** A program
that produces a dataset is doing the study's work; one that only pulls other
programs in and produces nothing is running them.

**Consequences:** Verified end to end by swapping two `%include` lines in the
messy fixture's driver, which is exactly how the mistake happens in practice.
Klew reports one Critical naming both steps, the dataset, and the line to move.
Unmodified, the fixture's driver is correctly ordered and RISK006 stays silent
— the near-miss that matters.

DEAD004 finds four programs in the messy fixture that `15_run_all.sas` never
reaches, including one that drives itself with `call execute` and is therefore
invisible to Klew. That one is a true positive by Klew's lights and a
half-truth in fact, which is why the rule is worded as a question.

Two things fixed as a consequence, both found by running the result rather than
by reasoning about it:

- The programs list sorted on total severity weight, so a program with five
  Mediums outranked one with a Critical. It now sorts on the worst single
  finding first. A Critical has to be the first row however tidy the rest of
  that file is.
- `Critical` now reads "Results at risk" rather than sharing "Needs attention"
  with High. A finding that means the output may be wrong must not look like a
  documentation gap.

Also corrected: the invariant test asserting "every rule in RULES-CATALOG is
registered" compared a hardcoded count, so the catalog and the registry could
drift in either direction unnoticed. It now reads the catalog headings.

---

## D019 — Cost estimation is removed
**Status:** accepted
**Date:** 2026-08-03
**Schema:** 0.2.0 → 0.3.0 (breaking — a field is removed)

**Context:** An external review of the first full report (`KLEW-REBUILD-SPEC.md`,
R6) put it plainly: `total_estimated_cost_hours: 1.15` tells a study lead their
entire codebase carries seventy-five minutes of technical debt. Nobody believes
that, and once one number on a page is disbelieved the rest goes with it.

The estimate was never calibrated. `duplicated_lines × (occurrences − 1) ×
0.05 hours` is a plausible-looking formula with no evidence behind either
constant, and the fixture it was tuned against averages thirty lines per
program. It produced a number precise to two decimal places and accurate to
nothing.

It was also answering a question nobody asked. A lead does not need to know how
many hours it would take to tidy the code; they need to know what will bite them
before database lock.

**Decision:** Removed entirely — `Finding::estimated_cost_hours`,
`ProjectMetrics::total_estimated_cost_hours`, `DraftBuilder::cost_hours`,
`registry::total_cost_hours`, `AnalysisContext::hourly_rate` and
`maintenance_factor`, and the `[cost]` config block.

DUP001 keeps the line count it used to compute cost from, because "the same ~23
lines appear in 3 places" is what makes that finding recognisable in a list.
That is a description, not an estimate.

The rules catalog's sixth writing principle changes from "conservative cost
estimates" to "no number nobody believes". A rule may say a thing is expensive;
it may not attach an hour figure without calibration that does not exist.

**Consequences:** Breaking, hence 0.3.0. Removing a field cannot be papered
over with `#[serde(default)]` the way the 0.2.0 additions were, so a 0.2.0
report will not deserialize — which the `--compare` guard already refuses on
the minor version, for exactly this reason.

Cost estimation can return in a paid tier with real calibration behind it:
timing data from actual remediation, not a constant someone picked. Until then
its absence is more honest than its presence.

Rejected: keeping the field in `audit.json` while hiding it from the HTML. That
leaves a number we do not believe in the public contract, where someone else
will build on it.

---

## D020 — A realistic-scale fixture, and what it revealed
**Status:** accepted
**Date:** 2026-08-03

**Context:** `KLEW-REBUILD-SPEC.md` §9 measured the corpus and found every
threshold in the tool was calibrated against a toy: `messy_study` averaged
thirty lines per program against a real 200–800, its largest file was
forty-six lines, and it had seven macros against a real thirty to sixty. Any
display or threshold work done before fixing that would have to be redone.

**Decision:** `fixtures/projects/abc001_study` — 31 files, 2,931 lines,
47 macros, written from scratch, reading-validated, never sanitised from real
code (`FIXTURES.md`). It reproduces the shape of real work: five SDTM
mappings, five ADaM datasets, four outputs produced through wrapper macros,
two QC programs with `PROC COMPARE`, a driver, an adhoc program nothing runs,
a four-level `%include` chain, a circular macro pair, and a legacy macro file
nothing calls.

`messy_study` is **kept**, not replaced. The spec asked for it to be rebuilt,
but four rules' near-miss fixtures depend on its specific pathologies, and a
small targeted fixture and a large realistic one answer different questions.
`abc001_study` is the calibration fixture; `messy_study` stays the pathology
one.

| | messy_study | abc001_study |
|---|---|---|
| lines/program | 30 | 95 |
| largest program | 46 | 586 |
| macros | 7 | 47 |
| avg complexity | 3.74 | 6.76 |

**What it revealed, which is the point:**

**`avg_complexity` measures nothing.** It averages programs and macros
together. On this fixture programs average 13.5 and macros 2.3, so the
reported 6.76 describes neither — and a study is scored *less* complex for
having a large helper library. R7 called it "meaningless without a benchmark";
it is worse than that, it is not a coherent population. It should be split or
dropped.

**RISK002's threshold is not yet tested at scale.** ADLB reaches complexity
179 across 586 lines and the rule stays silent, correctly, because the file is
well commented. Nothing in the corpus is both large and undocumented, so the
complexity threshold of 20 remains unvalidated — and 20 is plainly too low for
programs when an ordinary ADaM program reaches 15–26.

**DUP001 holds up.** 47 macros and 2,931 lines produced four clone groups, not
noise. The 50-token threshold looks right.

Left for R22: the recalibration itself, which needs the display work first —
retuning against a report that still enumerates every instance would tune the
wrong thing.

---

## D021 — Uncalled macros were walked in hash order
**Status:** accepted
**Date:** 2026-08-03

**Context:** Found by adding `abc001_study` to the invariant suite. Two runs
over identical, unchanged code produced findings in different orders — the
same rule, same file, same text, different line. `the_same_project_always_
produces_the_same_findings` caught it on the first run at the new scale.

The cause: a macro nothing calls is walked once with unbound parameters
(D012), and the set of those was iterated straight out of a `HashMap`. Their
facts were emitted in hash order, so every edge and every finding derived from
them moved between runs.

It had been latent since Phase 3. `messy_study` has two uncalled macros, where
two runs usually agree by chance; `abc001_study` has sixteen, where they never
do. **This is the second nondeterminism bug in the project from the same
cause** — clone detection had it in Phase 5 — and both were invisible until a
fixture was large enough.

**Decision:** Sort by source position before walking. Regression test runs the
parse twenty times and compares, because a single repeat proves nothing about
a hash order that is stable within a process for a given key set.

**Consequences:** A report that changes between runs over unchanged code
cannot be audit evidence, and it silently breaks `--compare`, which reads
reordering as findings appearing and disappearing — the exact opposite of what
happened. Verified end to end: two full runs of `abc001_study` now produce
byte-identical `audit.json`.

The lesson is about fixtures, not about this bug. Both nondeterminism defects
were found by scale, not by reasoning, and neither would have been caught by
another hand-written unit test. Any remaining `HashMap` iteration that feeds
output ordering is suspect and worth auditing deliberately rather than waiting
for a third instance.

---

## D022 — Findings aggregate into cards; the aggregation scope is a property of the rule
**Status:** accepted
**Date:** 2026-08-03

**Context:** `KLEW-REBUILD-SPEC.md` R1: ten hardcoded paths in one setup file
produced ten cards that differed only in a path nobody read twice. The reader's
unit is the decision, not the occurrence.

R2 asked for de-duplication on `key` as well. There was nothing to de-duplicate
— 59 findings, 59 distinct keys — and the pair the spec pointed at was two
genuine hardcoded paths in two different files, both of which have to be fixed.
Merging them would have hidden one. R2 is therefore closed as not-a-defect, and
the risk it was reaching for is covered by a test instead: aggregation must not
produce two cards sharing a key, because a merged card takes the first
occurrence's title and a collision would silently drop one from the baseline
and from `--compare`.

**Decision:** `Aggregation` is declared per rule, and the registry does the
merging so no rule can get the shape subtly different.

- `PerFile` — findings *inside* a file, where the file is what someone opens
  to fix them. HARD001, DEAD001, EFF001, DOC002, MAINT001,
  TRACE001.
- `PerRule` — findings *about* whole files, where the occurrences are the
  files and separate cards say one sentence once per program. DOC001, DOC003,
  MAINT002, DEAD002, DEAD004, TRACE004.
- `None` — every occurrence is its own decision: RISK003 (a cycle), RISK006
  (an ordering fault), RISK001, DUP001 (already spans its occurrences),
  TRACE002, TRACE003.

`Rule::thing()` returns the **plural** noun phrase. The first cut derived it by
appending `s` to a singular and produced "3 dataset read repeatedlys" and "7
dataset created but never useds" — English inflects the head noun, not the end
of the phrase, and nothing finds the head reliably. The rule states it.

A card standing for one occurrence keeps that occurrence's own title, which is
more specific than any count.

**Consequences:** On `abc001_study`, 62 problems become 29 cards and 37
limitations become 7. On `messy_study`, 41 become 20.

Aggregation forced a text change that was overdue. A merged card's detail
cannot name one occurrence — "2 starting inputs to this study" followed by
"Some program here reads RAW.DEMOG" is worse than either alone. The detail for
every aggregating rule is now about the kind of problem, and the specifics live
in the instance rows, which is also most of what R15 asked for.

Below the spec's target of fifteen cards it is not: 29 on a 31-file study is
roughly one card per program. Whether that is too many is a calibration
question (R22) and not an aggregation one — the remaining counts are DEAD001
across seven macro files and DOC002 across six macros, which are genuinely
seven and six separate files to open.

Snippets are dropped from aggregated cards. One snippet out of seven would be
arbitrary, and the rows carry every line to go to.

---

## D023 — Programs have roles, and the run order is shown by role
**Status:** accepted
**Date:** 2026-08-03

**Context:** `KLEW-REBUILD-SPEC.md` R9 and R10. The run order was flat waves,
and wave 1 of `messy_study` contained the macro library, four SDTM programs,
the driver that runs all of them, and two programs nothing runs. Every
statement in it was true and a lead learned nothing: a driver does not run
*alongside* the programs it runs.

**Decision:** `ProgramRole` — Setup, MacroLibrary, Driver, Production, QC,
Output, Adhoc, Unclassified — inferred deterministically, carried on `Entity`,
and overridable per program in `klew.toml`.

The order of the tests is the design. QC is checked before Output because a QC
program writes datasets nothing reads and would otherwise look terminal;
MacroLibrary before Production for the reason below.

**Driver has one definition, not two.** RISK006 already had one (D018), and a
second that disagreed would be a defect waiting to happen. `is_driver` now
lives in `klew-graph::roles` and both use it. It keeps D018's threshold of two
includes rather than the spec's three — a study with two analysis programs
still has a driver, and the discriminator doing the real work is "produces no
data of its own".

**Deviation from the spec, deliberate:** R9 defines `Output` as "produces
RTF/PDF/XLSX output **or writes no dataset consumed by anything else**". The
second clause misfiles a terminal ADaM dataset: `14_adam_adtte.sas` has no
table built on it, so it would be labelled an output program. Output means
"produces a deliverable" and nothing else; a terminal analysis dataset is
Production. There is a test for exactly that case.

**Four things the graph could not see.** The first classification run on
`abc001_study` got five of thirty-one wrong, and each was a distinct defect:

- Five macro libraries came out `Production`, because their macros contain
  `data &out; set &data;` and from the graph that is a program writing
  datasets. Whether a step sits inside a `%macro` is block structure, so it is
  now supplied by the caller as `ProgramFacts::macro_only`.
- `study_formats.sas` came out `MacroLibrary`, because `Defines` carries
  `PROC FORMAT` as well as macros and the check looked only at the edge kind,
  not the target kind.
- `91_adhoc_review.sas` came out `Production`, because it writes a work
  dataset and reads it back. A self-read is not feeding anything, so
  "writes something used" now excludes the writer itself.
- `m_legacy.sas` came out `Adhoc` for the first reason above.

`ProgramFacts` exists because of these: the graph is the wrong place to ask
some of these questions, and pretending otherwise produced confident wrong
labels on which the whole execution order is built.

**Consequences:** All 31 programs in `abc001_study` classify correctly, and
the run order reads the way a study runs:

```
Setup / Macro libraries / Driver      (outside the waves)
Wave 1  the five SDTM programs
Wave 2  ADSL
Wave 3  ADAE, ADVS, ADLB
Wave 4  ADTTE
QC / Outputs / Not reached by any driver
```

Waves are computed over `Production` only. QC and Output programs do have
dependencies, and putting them in waves is not wrong — but it is not how a
study is run or discussed, and the bands match both.

Nothing is guessed. `qc_libraries` and `qc_patterns` default to empty, because
a library called `qc` does not mean QC everywhere; `PROC COMPARE` needs no
configuration because it does. An unrecognised role name in `klew.toml` fails
the run rather than being ignored, or the user would believe they had set
something they had not.

---

## D024 — Deliverables, QC coverage and impact are in the contract
**Status:** accepted
**Date:** 2026-08-03

**Context:** R11–R13. Impact and provenance existed as viewer JavaScript
(D014); QC coverage did not exist at all until roles landed (D023). None of it
reached `audit.json`, so a validation document or the next tool along would
have to re-implement the traversals.

**Decision:** `Deliverable`, `QcCoverage` and `Impact` in `klew-model`,
computed in `klew-graph`, carried in `AuditResult`. The viewer now reads
`traceable` from the contract rather than working it out again — a report used
as evidence must not be able to disagree with its own JSON.

Also `klew impact <project> <name>`, printing what to re-run and which
deliverables could move, because that answer ends up in a change-control form.
A bare member name matches any library; two matches is an error naming both
rather than a guess.

**Judgement calls:**

*A deliverable is an output file **or** a permanent dataset nothing reads.*
The spec said "for each Output program". Restricting it to files would have
hidden `ADAM.ADTTE` — terminal, shipped, and with `&evtsrc` in its chain, so
the one deliverable in the fixture that is **not traceable**. Nothing
downstream means nothing has ever forced anyone to look, which is exactly why
it belongs in the list.

*QC coverage is "a QC program wrote its own version", not "read it".* The first
implementation used reads and marked `SDTM.DM` and `SDTM.EX` as QC'd by a
program that had only used them as inputs to its independent rebuild. A false
pass on the one view where a false pass is worst. Matching on member name
across libraries — `QC.ADSL` against `ADAM.ADSL` — is what double programming
actually produces.

**Five defects the first run surfaced**, all found by looking at the output:

- Ten `&OUT@MACROS/M_CORE.SAS:42`-style entities came out as deliverables:
  `is_permanent` tested for a dot in the name, and the placeholder for an
  unresolvable write contains one, from the `.SAS`. Resolution is now checked
  first.
- `QC.ADSL_COMPARE` and `ADHOC.REVIEW_SNAPSHOT` were deliverables — permanent
  and unread, but nobody's product. Only what Production and Output programs
  write counts.
- `ADAM.ADTTE` was **missing**, because `%nobs(ds=adam.adtte)` reads it for a
  log message and that made it look like an intermediate. Self-reads excluded,
  which is the third time that distinction has mattered.
- `LB_SHIFT_COUNTS` appeared twice, once from `PROC EXPORT` and once from the
  same macro being configured in `klew.toml`. Configuring a wrapper whose body
  already contains a recognised construct double-counts; the fixture's config
  was the error and it is removed. **Not fixed in the tool** — worth knowing
  before anyone hits it.
- Impact was computed for every `WORK` dataset. Restricted to permanent ones:
  182 rows to 34. I first justified this as a size fix after attributing a
  600 KB jump to it; measuring showed impact was 10 KB and the growth was
  simply `abc001_study` being larger than `messy_study`. The restriction still
  stands on its own — nobody asks what depends on `WORK.AE_COUNTS` — but the
  original reason was wrong and the comment now says so.

---

## D025 — The viewer had no execution coverage
**Status:** accepted
**Date:** 2026-08-03

**Context:** While wiring D024 I left a reference to a variable I had just
deleted. The result: `renderTabs` threw at the first tab, the loop aborted, and
the report shipped with **one tab out of nine**. All 349 Rust tests passed.

`viewer/app.js` is roughly half of what a user actually touches, and nothing in
the suite executed a line of it. The report tests read it as a *string* — to
check that no URL appears in it — which reads like coverage and is not.

**Decision:** `viewer/smoke.mjs` renders every tab against a real `audit.json`
under a stub DOM and fails on any throw. Run after touching the viewer, and
across fixtures — `clean_study` and `broken_study` exercise empty and degraded
paths the realistic one does not.

`renderTabs` also wraps each render, so a failure degrades to one broken panel
with the stack in it rather than a blank report. The report has to render from
a `file://` path on a machine with no network and no console open; a silent
abort there is unrecoverable for the reader.

**Consequences, and two things the test taught by failing:**

The first version reported `ok` against a deliberately broken renderer. Only
the first tab renders on load — the rest render on click, and the stub's
`addEventListener` did nothing, so it exercised one view in nine. A test that
cannot fail is worse than none, because it is trusted.

Once it fired the handlers it reported two healthy views as broken, because the
stub had no `value` on an input. A false alarm costs as much trust as a missed
failure, and the fix is a faithful stub, not a weaker assertion.

Not a browser and not a framework, deliberately. It catches undefined
identifiers, renamed helpers and wrong property names — the class that was
getting through. Layout, CSS and real event behaviour still need eyes.

---

## D026 — How findings are written
**Status:** accepted
**Date:** 2026-08-03

**Context:** R15–R17. Details ran to seventy-one words and explained the same
concept on every card; two rules spoke in the first person; and every path was
shouted in the normalised uppercase the graph uses for matching.

**Decision, and it is now the rule for any new finding:**

**Three lines.** Title says what, `detail` says what and why in one short
paragraph, `remedy` says what to do. Details measured 25–71 words before and
are under 40 now, most under 30. A concept gets explained once — RISK003 no
longer spends four clauses teaching what a circular dependency is.

**No first person.** "Klew could not work out the dataset name `&outds`"
becomes "The dataset name `&outds` is built while the job runs. Lineage stops
here." The finding is about the code, and a report that talks about itself in
an audit document reads as unserious.

The exception, kept deliberately: RISK005's remedy still says "this is a Klew
bug worth reporting". There the tool genuinely is the subject — naming it is
accurate, not self-reference.

**Display names, not matching names.** `AnalysisContext::display_name` returns
paths and macro names as written; `entity_name` stays for matching. Dataset
names stay normalised, because `ADAM.ADSL` is how a dataset is written in a
spec, an SAP and a define.xml — uppercase there is the convention rather than a
leak. The spec asked for original casing throughout; this is the one place it
would have been wrong.

**Consequences:** 79 findings across five fixtures — one detail over forty
words, no first person, no shouted paths.

Aggregation (D022) forced one more correction here. TRACE001's detail still
opened with "reads at line 42" on a card standing for nine references. Any rule
that aggregates must describe the *kind* of problem; the instance rows carry
the specifics. That is now true of every aggregating rule, having been missed
twice.

---

## D027 — Three views, not nine tabs
**Status:** accepted
**Date:** 2026-08-03

**Context:** `KLEW-REBUILD-SPEC.md` §6. Nine tabs was what happened when each
capability arrived as its own: Deliverables, QC coverage, Your programs, What
changed, Impact, Run order, All problems, Data flow, What Klew could not
follow. The labels wrapped into three lines at an ordinary window width, and
nothing said where to start.

**Decision:**

- **Study map** (opens here) — what the study produces, execution order by
  role, QC coverage, every program, data flow. Sections rather than tabs, so
  the whole shape of the study is one scroll.
- **Risk** — only what threatens the output.
- **Findings** — everything else.
- **Impact** — kept separate because it is a *query*, not a view: you arrive
  with a name in mind.
- **What changed** — appears only when `--compare` was used. A tab reading
  "What changed (not compared)" wastes a click on every first run.
- **Coverage** — a collapsed footer under every view, per the spec. Always
  reachable, never in the way, never counted in a total.

**What qualifies as Risk** is a short, explicit list — RISK001, RISK003,
RISK005, RISK006 — plus two things that are not findings at all: deliverables
that cannot be traced to raw data, and produced datasets with no independent
check. Missing headers and hardcoded paths are real work and are not risks.
Keeping the list short is the whole value; a Risk view that fills up is a
Findings list with a different name.

**An empty Risk view is a result**, and says so rather than showing nothing.

**One deviation, flagged rather than taken silently:** the spec says Findings
should be grouped by rule. An earlier decision in this project — made by the
project owner when asked directly — organised the report around *programs*,
because that is what someone opens to fix something. Rather than overriding
either, Findings groups by program by default with a switch to group by rule,
which is what a cleanup sprint wants.

**Consequences:** Four tabs on a first run, five with a comparison. On
`abc001_study` the Risk view holds three structural findings, three untraceable
deliverables and eight unchecked datasets — rendered as three sections, not
fourteen cards. `clean_study` shows five, all genuine: it deliberately QCs only
part of what it produces.

Two things fixed while doing it:

The study-inputs table listed `&data` four times — placeholder names from macro
bodies nothing calls, shown to a data manager as things the study depends on
arriving. The same resolution check that fixed deliverables in D024 was never
applied here. 29 rows became 14, every one a genuine `RAW.`, `DICT.` or `REF.`
input.

`section()` swallows a throw into "This section could not be drawn", which is
right for the reader and invisible to a test — the exact trap that let D025's
bug through. The smoke test now looks for that message as well as the view-level
one, and was verified by breaking a section deliberately.

---

## D028 — The header answers "should I worry", and two project metrics are gone
**Status:** accepted
**Date:** 2026-08-03

**Context:** The stats bar reported counts — programs read, things to fix, of
them important, programs affected, gaps. Every one of them is a number a reader
has to interpret before it means anything. Seven deliverables is neither good
nor bad. Alongside them `ProjectMetrics` carried `avg_complexity` and
`duplication_ratio`, neither of which was ever displayed, and `avg_complexity`
was shown in D020 to average programs (13.5) and macros (2.3) into one figure
that describes neither population.

**Decision:** Each header figure now carries a qualifier line saying what it
means: `7 programs produce final outputs / 4 of them trace cleanly to raw data`.
Four figures, in the order a reader worries about them — deliverables and their
traceability, serious problems, dataset names that could not be followed,
programs nothing calls. `avg_complexity` is removed from the contract.
`duplication_ratio` stays in the JSON but is not headlined; it is interpretable
("5% of the code is duplicated") and cheap to keep. `resolution_coverage` is
kept and displayed in the coverage footer as a sentence.

**Consequences:** Removing `avg_complexity` is a schema change, folded into the
0.3.0 break already in flight. Nothing is lost: per-entity complexity is where
the meaning was, and the rules threshold on that.

The header counts distinct dataset *names* while `resolution_coverage` is over
*references*, so the two figures do not reconcile by subtraction. Both are
labelled with their denominator rather than picking one and forcing the other
to match — the reference figure is what the rules use, and the name count is
what a reader can act on.

The coverage footer no longer says N things "could not be followed". TRACE004
reports the study's starting inputs, which is a boundary of the analysis rather
than a failure of it, and counting it as a gap made a fully-resolvable project
read as having one. "N limits on what Klew could see" covers both.

---

## D029 — A macro's documentation is written above it, not inside it
**Status:** accepted
**Date:** 2026-08-03

**Context:** R22 called for recalibrating every threshold against
`abc001_study`. Measuring the distributions first turned up something the
thresholds could not explain: all 47 macros in the fixture had a
`comment_ratio` of exactly 0.000, in files that plainly contain comments.

A macro's metrics are measured over its `%macro`…`%mend` token range. SAS
convention puts the documenting comment directly *above* `%macro`, so the
body genuinely contains none. Every well-documented macro was scoring the
maximum documentation penalty — 15 of DESC_STATS's total risk of 20.25, 74%
of its score, for a comment sitting one line above the range being measured.

**Decision:** `with_header_comment` extends a macro's range backwards over the
comment block attached directly above the definition. A blank line detaches
it, so a file header separated by one belongs to the file rather than to
whichever macro happens to be defined first.

**Consequences:** 38 of 47 macros are now measured as documented; the median
macro risk score falls from 22.0 to 9.0, and the nine genuinely undocumented
macros stand out instead of being lost in a population where everything
scored the same penalty.

No finding count changed — no rule was gated on macro comment ratio, because
`DOC003.min_loc` (50) excludes macros that top out at 18 lines. The bug was
invisible in the findings and lived entirely in the risk scores, which is why
measuring distributions found it and reading the rules did not.

**On the thresholds themselves:** none were changed. Every one sits at or
above the 90th percentile of the population it judges; the table is in
`RULES-CATALOG.md`. The prior note that `RISK002.complexity_threshold = 20`
was too low is withdrawn — 20 is exactly p90 for programs, 3 of 31 cross it,
and it fires on none of them because all three are well commented. It was an
assumption, and the measurement does not support it.

`DUP001` was the one rule with thresholds baked into the code rather than
read from config; they are now `DUP001.max_copies` and
`DUP001.large_clone_tokens`, at their previous values.

---

## D030 — A macro call in statement position ends the statement
**Status:** accepted
**Date:** 2026-08-03

**Context:** Found by pointing Klew at `fixtures/harness/`, SAS written for the
execution harness rather than as a fixture. Klew reported `%ENSURE_DIR is
called but never defined here` about a macro defined 40 lines above the call,
plus a `%mend` with no open definition.

`at_statement_start` was set by one rule: the previous token was a semicolon.
A macro invocation needs no terminating semicolon in SAS, so after

```sas
%require(KLEW_PROJECT, &project)
```

the statement never ended, and the `%macro` below it was never dispatched as a
definition. Minimal case — Klew found `A` and did not find `B` at all:

```sas
%macro a(x); %put &x; %mend a;
%a(1)
%macro b(y); %put &y; %mend b;
```

Everything below such a call was lost: the definition, the datasets its body
reads and writes, and its call edges. It surfaced as a false TRACE003 and a
lineage graph missing whole programs' worth of references — rule 4's failure
mode exactly, a confidently wrong graph rather than a reported gap.

**Decision:** A `MacroCall` token in statement position whose name is not a
macro-language keyword is a user macro invocation, and it ends the statement
at its closing parenthesis — or at the name, when there is no argument list.
`is_macro_keyword` in `extract.rs`, which already listed the macro statements
and functions, became `pub(crate)` and is the test.

**Consequences:** Two conditions carry the safety, and both have a test.

*Statement position only.* `data out%suffix(1);` uses a call mid-statement,
where it must not terminate anything. `dispatch` is only reached at a
statement boundary, so this holds by construction.

*Keywords excluded.* `%put Data is fine;` is a macro statement running to its
semicolon. Ending it after `%put` would read `Data` as the start of a step and
invent a data step that is not there. This is the near-miss test.

An unbalanced `(` consumes only the macro name rather than the rest of the
file, so a malformed call costs one statement and not the whole parse.

No fixture project changed — all five produce byte-identical audits, which is
why the bug survived to Phase 8. Every macro call in the corpus ended with a
semicolon, so the corpus was tidier than real SAS. `fixtures/parser/
macro_call_no_semicolon.sas` now carries the pattern, with hand-written
entries in both `expected.toml` and `expected_blocks.toml`.

The lesson is cheaper than the bug: running newly written SAS through Klew is
itself a test, and one the fixture corpus could not perform on itself.

---

## D031 — Entities Klew invented are marked, and never counted
**Status:** accepted
**Date:** 2026-08-03

**Context:** An unresolvable reference is keyed by where it appears, so `&OUT`
in two macro bodies becomes two nodes (D0xx, `build.rs`). That is deliberate
and load-bearing: merging them would draw an edge between unrelated programs,
which is a fabricated claim and worse than a missing one.

They were also being counted. `dataset_count` read 176 on `abc001_study`, of
which 23 were names like `&OUT@MACROS/M_CORE.SAS:42`. A study lead knows
roughly how many datasets their study has; a visibly wrong number makes every
other number on the page suspect, which is a disproportionate cost for a
figure nobody needed.

**Decision:** `Entity.is_synthetic`, set at intern time by the code that
fabricates the name rather than inferred from the resolution later — the two
could otherwise drift. Synthetic entities stay in the graph, and are excluded
from `dataset_count`, from `impact` sets, from `klew impact` output, and from
the graph diagram unless `--all` is passed.

They are not hidden: each is already reported as a TRACE001 occurrence with
its file and line, and the header states how many dataset names could not be
followed. Reported once, as a count, rather than as forty-odd fake datasets.

**Consequences:** `dataset_count` falls 176 → 153 on `abc001_study`. That is
still not a number a lead recognises, and excluding more would be wrong: the
remaining 124 are `WORK` intermediates, which genuinely exist.

So the CLI stopped reporting one total. It now says "29 datasets in libraries,
124 in WORK" — two figures that are each defensible, instead of one that is
accurate and unrecognisable. The permanent count is the one that matches what
someone believes about their own study.

`is_synthetic` is a fact about provenance, not about resolution.
`PartiallyResolved` names like `&out.__ls` keep their known part as their
identity — Klew read that from the source, only incompletely — so they are
real, and the near-miss test holds them so.

---

## D032 — Unbounded risk inputs scale logarithmically, not to a hard cap
**Status:** accepted
**Date:** 2026-08-03

**Context:** Every risk component normalized linearly and clamped at its
threshold. On `abc001_study` that produced:

```
13_adam_adlb.sas   complexity 179, 586 lines, fan-in 26   risk 66.5
12_adam_advs.sas   complexity  26, 210 lines, fan-in 14   risk 65.7
```

Both complexities clamp to 1.0, both fan-ins clamp to 1.0, and the single file
in the study that is genuinely in a different category came out eight tenths of
a point above an ordinary ADaM program. The ranking carried no information
exactly where a reader most needed it.

The earlier reasoning — "a program twice as complex as the threshold is not
twice as risky, both are past what a person can hold in their head" — is true
about *comprehension* and wrong about *ranking*. Something has to be at the
top of the list, and it should be the right thing.

**Decision:** Two curves, chosen by what the input measures.

`ratio` stays linear-and-clamped for inputs that are a **bar to clear**:
comment ratio, duplication share, staleness. Twice the required comments is
not twice as good.

`unbounded_ratio` is logarithmic and saturates at ten times the threshold, for
inputs with **no natural ceiling**: complexity, fan-in, unresolvable
references. Logarithmic because the step from 20 to 40 is real and the step
from 160 to 180 is not.

**Consequences:** ADLB now scores 45.3 against 25.2 for the next program —
1.79×, a twenty-point gap. It reads as a different category, which was R27's
acceptance test.

Absolute scores fall across the board, because reaching a threshold is no
longer the top of the scale. That is the point, and the score was always a
ranking device rather than a percentage of anything. Two tests state the new
meaning directly: 100 requires the saturation point, and sitting exactly at
every threshold must leave room above it.

Applying the log curve to `comment_ratio` would have been a real regression —
a program with 20% comments would carry half the documentation penalty instead
of none. That near miss has its own test.

Chosen by measurement, not preference: linear, soft saturation `v/(v+t)`, and
log at 10× and 20× were each run over the fixture. Soft saturation gave a
1.3× gap, log at 20× flattened the mid-range, log at 10× gave 1.79×.

---

## D033 — RISK001 ships with ADSL excluded
**Status:** accepted
**Date:** 2026-08-03

**Context:** RISK001 fired High on `ADAM.ADSL` for having ten dependents.
`RULES-CATALOG.md` predicted this when the rule was written and deferred it.

ADSL feeding every table is the study design working. The finding is true in
the narrow sense and fires on every study built this way, and a High that
always fires trains a reader to skip Highs — which then hides the circular
macro dependency sitting next to it, which is real.

**Decision:** Datasets whose member name is `ADSL`, in any library, are
excluded from RISK001 outright rather than given a higher threshold. Shops
with their own structural hubs add them under `[rules.RISK001]
ignore_entities`; this is a shipped default, not the whole list.

Fan-in relative to the project's own distribution was the spec's alternative
suggestion. Rejected after measuring: it selects the same entities on
`abc001_study`, and it would make a finding appear or disappear because an
unrelated program was added to the folder — the same input producing a
different verdict depending on what else is in the directory.

**Consequences:** Two Highs remain on `abc001_study`, and both survive the
test the spec set — would a lead escalate this? `%ASSERT_EXISTS` breaks twelve
places if it is wrong and nothing about the design requires that, and the
circular macro pair has no correct run order.

Both RISK001 fixtures moved from ADSL to ADEFF. The trigger had to, since it
was built on the newly excluded dataset and was failing. The near-miss did not
have to — it would have passed either way, and that was the reason to change
it. A near-miss that passes because of the exclusion *and* because it is under
the threshold tests neither.

Problem cards on `abc001_study` land at 13 against the spec's target of 12,
of which 9 are above Info. The remaining cards are each a distinct kind of
decision, and no two could be merged without hiding one of them. Raising a
threshold to reach a round number would suppress real findings, so the count
stands and the thresholds stay where D029 calibrated them.

---

## D034 — Traceability is about the data, not the output's filename
**Status:** accepted
**Date:** 2026-08-03

**Context:** Found while writing the opening verdict (R31), because putting
two figures next to each other made them disagree in public. `clean_study`
reported, on the same screen:

```
Klew verified 100% of dataset references.
0 of 1 thing this study produces traces cleanly to raw data.
```

`clean_study` is the fixture that exists to be exemplary. Its one deliverable
is `ods rtf file="&study_root/tfl/&file..rtf"`, and `&study_root` comes from
the environment — the single-configurable-root pattern Klew's own HARD001
remedy tells people to adopt. Every dataset behind it resolved literally.

`worst_resolution` folded the deliverable's own name in with its data chain,
so Klew was penalising the practice it recommends, and saying so in the
headline.

**Decision:** `traceable` and `worst_resolution` describe the **data chain**.
The deliverable's own name is excluded; the entity carries its own resolution
for anyone asking which file this is, which is a different question with a
different answer.

**Consequences:** A second defect surfaced under the same fix. The edge scan
took every edge whose `from` was on the chain, which included everything else
those programs write — `T_14_3_5_LBSHIFT` was reported untraceable because
the program that builds it also exports an unrelated CSV to a macro-built
path. Both endpoints must now be on the chain.

On `abc001_study` the count goes 4 of 7 to 6 of 7. The three that changed were
false negatives. What remains is `ADAM.ADTTE`, breaking at
`programs/14_adam_adtte.sas:35` on `set &evtsrc` — a genuine break in the
data, and the one the rebuild spec's own example picks out.

The general lesson is worth keeping: both defects had been in the deliverables
code since it was written and neither was visible while the number sat alone
in a table. Putting `100%` and `0 of 1` in adjacent sentences is what made
them impossible to ignore.

---

## D035 — An aggregated card's text may not quote one occurrence
**Status:** accepted
**Date:** 2026-08-03

**Context:** D02x made rules aggregate project-wide and rewrote the *title*
accordingly. The detail and remedy were left as they were, and a merged card
keeps the first draft's. So every aggregated card carried a sentence that was
true of one occurrence and asserted of all of them:

```
4 blocks of duplicated code      "all 2 copies have to be edited"
8 datasets read repeatedly       "programs/14_adam_adtte.sas opens WORK.ADTTE_PRE"
2 deeply nested programs         "at the deepest point 7 conditions"   (the other is 8)
7 macro variables set and never used   "was meant to use &COMPOUND"
3 long programs with almost no comments   "3% of the lines are comments"
```

`broken_study` is the clearest case: four unresolvable references on one card,
four different reasons, and the card explained all four as "`&&` or a `%do`
loop index".

Every one of these is a statement a reader can check against the rows
directly beneath it and find false. That is worse than vagueness — it is the
report being wrong about its own evidence.

**Decision:** Where a rule aggregates, the detail and remedy describe the
class and the specifics move to the row label. `WORK.AE_OCC — 6 times`,
`programs/21_tlf_ae_summary.sas — 8 levels deep`, `&source — depends on a
branch`. Nothing is lost: the rows already existed and already carried the
locations.

**Consequences:** Cards now read as four parts — what, where, why, fix —
which is what R32 asked for, and the brevity came from removing false
precision rather than from cutting explanation.

`explain()` in `traceability.rs` was deleted. It produced a full-sentence
reason for the card head, which is exactly the text that could not be correct
once a card stood for more than one reference; `short_reason()` replaces it on
the row.

The general shape of this bug is worth remembering: aggregation changed what
a card *stands for*, and every piece of text attached to it had to be
re-checked against the new meaning. The title was, at the time. The rest was
not.

---

## D036 — Four rules removed rather than left switched off
**Status:** accepted
**Date:** 2026-08-04

**Context:** A rule-by-rule review with the domain expert found four checks
nobody would act on.

- **HARD002** (hardcoded threshold in derivation logic) shipped disabled
  because of its false-positive rate. It had been disabled since it was
  written and nobody had ever turned it on.
- **EFF002** (repeated reads of one dataset) cannot be made correct. Reading a
  dataset twice — once for a count, once for the body — is ordinary code, and
  no static signal separates that from waste.
- **EFF003** (full read where subsetting is possible) rests on a judgement
  Klew cannot make: it never opens the data, so it does not know whether a
  dataset is large. It also treats `where=` and a subsetting `if` as
  interchangeable, which they are not when the condition tests a variable
  the step computes.
- **DEAD003** (macro variable set and never read) fires on `%let debug = 0;`
  left in a header. Harmless, and reported as a finding.

**Decision:** Delete all four — rule, fixtures, catalogue entry, and evidence
variant. `DEFAULT_DISABLED_RULES` is now empty, and the config example says
so.

**Consequences:** 42 rules become 38. The Efficiency category drops to one
rule (EFF001), which is the correct size for it: this audience is validating
numbers, not tuning runtimes, and three efficiency findings on a page dilute
the ones that matter.

A rule shipped disabled is the tell. It means the author knew it was not good
enough and left the decision to a user who has less context than they did.
Either the signal is worth acting on, or the rule should not exist —
`DEFAULT_DISABLED_RULES` staying empty is the invariant that keeps this
honest.

Rejected: keeping them behind a `--experimental` flag. Same problem with an
extra flag, and it would have to be tested and documented forever.

---

## D037 — A rule fires on the place that can answer the question
**Status:** accepted
**Date:** 2026-08-04

**Context:** A rule-by-rule review with the domain expert produced one question
about TRACE001 that turned out to be the whole problem: *"it shows that there
is a macro and the user uses it — what is the logic to show it as an issue?"*

On `abc001_study`, TRACE001 reported 23 unfollowable dataset names. Twenty-two
were macro parameters used inside the macro that declares them:

```sas
%macro sortu(data=, out=, by=);
   proc sort data=&data out=&out nodupkey; by &by; run;
%mend sortu;
```

Every one of those was correct code. `&data` is unknown *there* because the
macro is generic — that is what a macro is for. The lineage question has an
answer, and the answer lives at each call site, where the argument is written
out literally.

**Decision:** TRACE001 does not report a macro variable that is a parameter of
the innermost macro whose body contains the reference. SAFE011 gets the same
treatment from the other direction: it fired whenever *any* contributor to a
`MERGE` lacked `IN=`, which reported `merge a(in=x) b;` — the idiomatic form —
and it now fires only when no contributor carries one, at Info.

**Consequences:** abc001 goes from 23 TRACE001 rows to 1, and the 1 is
`&evtsrc`, a macro variable nothing in the study ever assigns. That is the
finding worth having: either it comes from outside the scanned folder or the
name is a typo and the step reads an empty dataset.

The general rule this is an instance of: **a finding belongs on the code that
could answer it.** A gap reported against a macro body points the reader at the
one place in the study that can never hold the answer, no matter how carefully
they read it. Before adding a rule, ask what the reader does next — if the
honest answer is "nothing, that code is fine", the rule is pointing at the
wrong line.

Rejected: suppressing only where the macro has a visible call site. It reads as
more careful and is worse. A macro nothing calls is DEAD001's finding, said
plainly; adding "and its lineage cannot be followed" says nothing new about
code that does not run. It also would not have covered the case it was written
for — a macro invoked through `call execute` is indistinguishable from an
uncalled one by edges alone.

**Closed by TRACE005.** A driver that builds its calls with `call execute` has
control flow Klew cannot follow, and it now says so on the driver rather than
on the parameters of whatever it happens to invoke.
`messy_study/programs/17_driver_call_execute.sas` was the fixture waiting for
it.

---

## D038 — Klew reads the files around the code, not only the code
**Status:** accepted
**Date:** 2026-08-04

**Context:** Klew analysed source and, where it was given them, log contents.
It had no way to answer three questions a validation lead asks first: does
every program have a log, did the QC comparisons keep their listings, and is
anything in these folders left over from a program that no longer exists.

**Decision:** A run's artifacts — logs, listings and deliverables — are read by
name and size and carried in the model as `RunArtifact`. Five rules read them:
RUN001 (a program with no log), RUN002 (a comparison with no listing), RUN003
(a log belonging to no program), RUN004 (a file of zero bytes), RUN005 (a
program with no code in it).

**Consequences:** Klew now makes claims about files it never opens. That is a
smaller claim than it sounds — a name and a size are facts, and "this program
has no log" needs nothing more — but it is a new kind of claim and the guards
matter more than usual, because **every rule here fires on absence**:

* Each stays silent unless the study supplied at least one artifact of that
  kind. A study with no `logs/` folder is not a study whose every program
  failed to run, and a rule that cannot tell those apart reports the whole
  study on the first run.
* RUN001 excludes setup files, macro libraries and files with no steps. Each
  has a different reason to leave no log and none of them is a defect.
* Macro-library detection reads block structure, not `entity.role`. Roles are
  attached at report assembly, so a rule reading the role always sees `None`
  — the defect that left QC010 unable to fire for two phases (D031).

**RUN003's first draft was wrong and the fixture now says so.** It reported any
`.log` *or* `.lst` whose stem matched no program. On `abc001_study` that fired
on `t_14_3_1_ae.lst`, `t_14_3_4_death.lst` and `l_16_2_7_1_sae.lst` — every
table listing in the study, all correctly named and exactly where they belong.

The distinction that fixes it is worth stating, because it is the whole basis
for this family: **a log is named for the program that wrote it, always. That
is the one naming convention SAS itself enforces.** Nothing else is. A QC
listing is named for its program and a table listing is named for its table,
and no rule can tell those apart from a file name. So RUN003 reads logs only,
and `RUN003_nearmiss/output/t_14_3_1_ae.lst` exists so the draft cannot come
back.

Rejected: inferring the convention from the study — "most listings here match a
program, so the ones that do not are orphans". It would work on some studies,
fail silently on others, and give no signal about which kind it was looking at.

**Left open:** an output is matched to no program at all, so nothing checks
that a deliverable named in a program was actually produced. That needs the
deliverable's file name from the parse joined to the output folder listing, and
it is the natural next rule in this family.

---

## D039 — The output name is not always in the code
**Status:** proposed
**Date:** 2026-08-04

**Context:** RUN006 and RUN007 assume a deliverable's file name can be read out
of the program that writes it, whether directly (`ods rtf file="t_14_3_1.rtf"`)
or through a wrapper named in `klew.toml`. That assumption is common and it is
not universal.

Reported from practice: some organisations drive output naming from a **table
of contents held outside the code** — typically a spreadsheet listing shell
number, title, and target file name — which a wrapper macro reads at run time.
In those studies:

* the program's name and its output's name have no relationship at all;
* the file name exists in no `.sas` file, so no amount of parsing finds it;
* the mapping is a document, and often a controlled one.

Klew resolves the wrapper's `file=` argument to a macro variable, reports it
under TRACE001 as unresolvable, and that is correct as far as it goes. But
RUN006 would then be unable to look for anything, and RUN007 would report a
folder full of correctly-produced deliverables as unexplained.

**Decision (design, not yet built):** a study can declare the mapping, and the
place for it is the `[layout]` block, which already holds the other facts about
a study that are true of the directory rather than the code.

```toml
[layout]
# ... folders as today ...

# The mapping from program to deliverable, where the code does not carry it.
# Each row: the program, and the file(s) it produces.
[[layout.produces]]
program = "programs/21_tlf_ae_summary.sas"
files   = ["t_14_3_1_ae.rtf"]
```

Two things this must get right, and both are decided now so a later session
does not re-argue them:

1. **A declared mapping is evidence, not a guess.** Where one exists for a
   program, it overrides what Klew read from the code — a team that wrote the
   mapping down knows what their wrapper does and Klew does not.
2. **A partial mapping must not turn into a full one.** Declaring three
   programs' outputs says nothing about the fourth. RUN007 counts a file as
   explained if *either* the code or the mapping accounts for it, and it keeps
   reporting how many deliverable names it could not read.

**Rejected:** reading the spreadsheet. It would mean a spreadsheet parser, a
dependency, and a guess at which column is which — for a file whose format
differs per organisation. The team can export the two columns Klew needs, and a
`klew.toml` block is reviewable in a way a binary is not.

**Until it is built,** a study of this shape should disable RUN006 and RUN007:

```toml
[rules]
disabled = ["RUN006", "RUN007"]
```

That is stated in `RULES-CATALOG.md` under both rules, because a rule whose
assumption fails silently is worse than one that is switched off on purpose.

---

## D040 — A check has a name before it has a status, and fan-in on a utility macro measures the wrong thing
**Status:** accepted
**Date:** 2026-08-04

**Context:** The human-readability spec sets one rule: *if a person outside the
programming team cannot read a line and know what it means, that line is
wrong.* Two things in the model failed it outright.

**Every check was an identifier.** `checks` held
`{rule, family, category, severity, instances, ran}` — 46 rows of `DEAD001 ·
Maintainability · Low · 11 · true`. This is the P21-style coverage list, the
thing a study lead most wants from the tool, and not one row said what had been
checked.

**Decision, part one:** `Rule` gains two required methods, `name()` and
`looks_for()`, and `CheckSummary` carries both. Required, with no default, so
the compiler stops a new rule reaching a report without them. `DEAD001` becomes
*"Shared code that nothing calls"*, and *"Macros defined here and never used,
which may be finished with or may be called in a way Klew cannot see."*

The ID stays in the JSON for filing a ticket. It was never a name.

**Decision, part two:** RISK001 no longer reports a macro that writes no data.

On `abc001_study` it reported five: `%ASSERT_EXISTS` at 32 callers (Critical),
and `%STYLE_OPEN`, `%STYLE_CLOSE`, `%STD_TITLES`, `%STD_FOOTNOTES` at 13 each
(High). None of them writes a dataset. `%STD_TITLES` being wrong means every
table has a wrong title, which somebody notices before lunch; `%STYLE_OPEN`
being wrong means no output at all. Neither can put a wrong number in a result,
which is the only thing RISK001 exists to say.

Those five sat above the two findings that mattered — errors in three run logs,
and two files that need each other — and a reader who scrolls past five Highs
scrolls past the sixth.

**This was the wrong measurement, not the wrong threshold.** Fan-in on a utility
macro counts how widely a good idea was reused; every guideline in the industry
asks for exactly that, and Klew was reporting it as a risk. Fan-in on a macro
that derives a variable counts how many results one mistake reaches. Only the
second is the sentence RISK001 writes.

**Consequences:** abc001 goes from 2 Critical and 10 High to 1 Critical and 6
High, and every one of the seven is something a person would act on. The
`a_utility_macro_everything_calls_is_still_a_finding` test asserted the
opposite and has been rewritten to assert the new behaviour, with the reversal
recorded in it — a test that encodes a premise has to change when the premise
does, and silently deleting it would lose the argument.

A second test holds the line the exclusion must not cross: a macro that *does*
write data still qualifies once the bar is low enough.

Rejected: excluding macros by name, or by a "utility" flag in config. Both make
Klew's judgement depend on what a shop calls things. Whether a macro writes a
dataset is a fact in the graph.

---

## D041 — One run, one report: the last of the cross-run machinery is gone
**Status:** accepted
**Date:** 2026-08-04

**Context:** Klew is a one-shot tool. Somebody points it at a folder, runs it,
reads the report, and does the same thing again next month against a fresh
copy. There is no server, no database, no history. The changelog feature was
removed for exactly this reason and `compare.rs` went with it.

`FindingStatus` survived that removal:

```rust
pub enum FindingStatus { New, Persisting, Accepted }
```

`Persisting` means "present in the previous run too". **Nothing ever set it.**
Every finding in every report was `New` or `Accepted`, and `New` is a lie by
omission — it reads as "this appeared since last time" in a tool that has no
last time.

**Decision:** `FindingStatus` is deleted. Acceptance is the one piece of state
that survives a run, and `acceptance: Option<Acceptance>` already carries it;
`Finding::is_accepted()` replaces the comparison. Two fields that had to agree
about the same fact are one field.

**Consequences:** the model stops implying a history it does not have.

**What is *not* history, and stays:**

* **`klew-baseline.toml`.** Not a memory of a previous run — a decision the
  team wrote down and put in version control. "Reviewed, accepted, because X,
  by Y, on Z" is the artifact an inspector asks for, and it is worth more than
  the finding it dismisses.
* **`Finding::key`.** Exists to match a finding against that file, not to
  diff two runs.
* **`ConfigSnapshot`.** The settings *this* run used, embedded in *this*
  report, so it explains its own numbers six months later. It is a snapshot of
  the configuration, not of a previous report. Badly named given the next
  point, and the name is kept because renaming a serialised field is a schema
  change for no reader's benefit.
* **`insta` snapshot tests** under `crates/*/tests/snapshots/`. Developer
  tooling, never shipped, never seen by a user. They hold the exact finding
  text for four fixture projects so that a change in wording or count shows up
  as a diff in review instead of being discovered by a user. They are the
  reason a claim like "TRACE001 went from 23 findings to 1" can be
  demonstrated rather than asserted.

The word "snapshot" doing three jobs in one repository is a documentation
problem, not a design one. This entry is where the distinction is written down.

---

## D042 — Chains become steps, deliverables become files, and schema 0.4.0
**Status:** accepted
**Date:** 2026-08-04

**Schema:** 0.3.0 → 0.4.0 (breaking — fields removed, `chain` superseded)

This entry is written late. Ten source comments referenced D042 before it
existed, and the schema was bumped without one at all — which CLAUDE.md rule 8
exists to prevent. The rule is right: a version number that changes with no
recorded reason is a version number nobody can reason about six months later.

**Context:** the precision spec's first line was that a chain is a set, not a
path.

```json
"chain": ["ADAM.ADSL", "SDTM.DM", "SDTM.AE", "SDTM.EX", ...11 more]
```

Every dataset reachable upstream, unordered, with no programs and no
direction. It cannot answer "from where, to what, through which program"
because that information is not in a set — and that is the only question the
traceability view exists to answer.

**Decisions**

1. **Chains are ordered steps.** `ChainStep { inputs, program, output, broken }`,
   source first. `WORK` is walked through and never named, but the *program*
   survives when a `WORK` dataset was its only link — losing it would break the
   chain in the picture while the data flows fine in the study. A step never
   lists its own output as an input: a `proc sort` over what the program just
   wrote is not provenance, and leaving it in made steps read as though they
   produced themselves.

2. **The break is carried on the step where it happens**, with the raw text,
   the line and what stopped Klew. Reported anywhere else it is a fact about
   the study; on the step it is a place to open.

3. **Deliverables are `EntityKind::Output` only.** A terminal ADaM dataset
   ships and is still not a deliverable: listing `adam.advs` under "what this
   study produces" beside `t_14_3_1_ae.rtf` invites a reader to count it as a
   table. Terminal datasets are reported as datasets.

4. **Seven metrics fields removed** — `dataset_count`,
   `findings_by_severity`, `findings_by_category`, `open_problem_count`,
   `accepted_count`, `limitation_count`, `duplication_ratio`. Five were
   computed as zero and never populated. `dataset_count` counted `WORK` and
   permanent together, which made 231 the headline for a study with 43
   datasets in it. `duplication_ratio` was a decimal nobody can act on — the
   duplicated blocks are reported with their line ranges, which is the same
   fact in a form somebody can open.

5. **Four arrays added** since 0.3.0: `checks`, `logs`, `artifacts`, and the
   `bands` inside `run_order`; then `clones`, `comparisons` and `independence`
   with the gap work. `Entity` gained `params`, `value_count` and `stage`.

**Consequences:** a consumer written against 0.3.0 breaks. That is the point of
a major-minor bump, and the viewer refuses a report whose minor exceeds the one
it was written against rather than rendering it and looking authoritative.

**On the late entry:** the rule is not paperwork. Ten comments pointed at a
decision that did not exist, which is worse than no reference — a reader
following one finds nothing and concludes the reasoning was never written down.
Write the entry when the code lands, not when somebody notices.

## D043 — a report that cannot say when it ran

**Status:** accepted
**Date:** 2026-08-04

**Context:** `generated_at` defaulted to `0`. `--now` existed to pin the clock
for a reproducible run, and nothing ever read the real one — so every report
Klew has produced was stamped 1 January 1970. The viewer noticed the absurd
date and hid it, which meant the bug was invisible from both ends: the JSON
carried a wrong number and the HTML carried none.

A report that cannot say when it was produced cannot go in a validation file.
Neither can one that cannot say how long it took, on what, or on which machine
— the questions asked when a report is filed rather than when it is read.

**Decision:** the clock defaults to the system clock; `--now` still overrides
it. `AuditResult` gains two `serde(default)` fields, and `SCHEMA_VERSION`
becomes **0.5.0**:

* `duration_ms` — wall clock for the run
* `platform` — `"windows x86_64"`

**Both are stamped by the caller after `audit::run` returns, never measured
inside it.** This is the part worth keeping. `audit::run` must produce identical
bytes for identical code: that property is what lets the suite compare whole
reports, which catches more than any assertion written by hand. A duration
measured inside the analysis would put a number that changes on every run into
every one of those comparisons, and the suite would have to either tolerate
flakiness or stop comparing whole reports. A test asserts the two fields come
back at their defaults and that two runs serialise identically.

**No timezone is recorded, and no dependency was added for one.** `std` has no
timezone API; `chrono` and `time` both exist to supply it. The report stores
UTC seconds and the viewer renders local time, reading the zone from the
browser — which is the reader's zone, and the reader's is the one that matters.
A report read in Basel should say Basel time whichever machine produced it. If
the *producing* machine's zone is ever genuinely needed, that is the point to
ask about a dependency, not before.

**Consequences:** a 0.4.0 consumer still parses a 0.5.0 report — both fields
default. The bump is honest rather than forced: the shape grew. `platform` is
deliberately coarse — OS and architecture, from `std::env::consts`, compiled in.
A hostname or username would say more and would put the client's machine into a
file that leaves the client's building.
**Also under 0.5.0**, added the same session and additive in the same way —
every one `serde(default)`, so a 0.4.0 consumer still parses:

* `Comparison.unfair_because` — why a PROC COMPARE cannot show the two versions
  agree. One definition, read by QC020 and by the report, after the two kept
  their own and disagreed.
* `CheckSummary.skipped_because` — why a check did not run, when the reason is
  not that somebody switched it off. A rule that needs something the study does
  not have used to return no findings, which the report printed as a pass.
* `StepContext.via_macro` — the macro a step was reached through, where it was
  reached through one. Facts from an included macro body belong to the
  including program, which is right: running the program is what causes the
  write. What was missing is *how*. The extractor built a `MacroBody` step
  context when it expanded a macro and discarded it as soon as the walk reached
  the DATA step inside, which built its own from scratch — so every write
  looked like the program's own, and nothing downstream could tell the two
  apart. That silently disabled the driver heuristic: a driver is a program
  that includes several others and derives no data itself, and one that called
  a single macro appeared to derive data, taking DEAD004 and the run-order card
  with it for the whole study. It is also why `RISK001` fired on nothing until
  it was rewritten to read the macro's body directly.

  Run order still counts a macro's writes as the program's — a step that writes
  through a macro really does write that dataset, and the wave it belongs to
  depends on it. Only the driver test asks the narrower question.

**Removed under 0.5.0, and not additive:** the `Evidence::UncheckedComparison`
variant, with rule QC021. The rule asked whether anything read `&SYSINFO` after
a `PROC COMPARE`. Almost nobody does — the outcome is read off the listing, by a
person — so the check fired on very nearly every QC program in every study. A
check that is always on carries no information; it only teaches a reader that
this report has a column they can skip, and that habit costs the rules that do
mean something. Removed rather than demoted, because there is no severity at
which an unconditional finding is worth a row.

`Evidence` is `non_exhaustive`, so a consumer matching on it already has a
wildcard arm and keeps compiling. A 0.4.0 report holding the old variant no
longer round-trips through 0.5.0 — acceptable because reports are regenerated
from source, never migrated.

---

## D044 — the reviewer works in the report, and the report carries the code

**Status:** accepted

**Schema:** 0.6.0 — `Finding::acceptance` becomes `Finding::review`, and
`FileEntry` gains `source`.

**Context:** two complaints, one week apart, that turned out to be the same
complaint.

- **`klew-baseline.toml` was a waiver list a person hand-wrote.** It held one
  bit — accepted or not — and to set it somebody had to leave the report, open
  a TOML file, and copy a key of the form `rule|file|title` without mistyping
  it. Nobody reviews that way. A reviewer reads a finding and says one of three
  things about it: I have not looked yet, I am looking, or this is dealt with —
  and the middle one, which is the state most findings are in on the day
  anybody asks, could not be expressed at all.
- **Every location in the report was a line number nobody could look at.**
  `programs/adam/54_adlb.sas:118` is a reference to evidence, not evidence.
  Reading a finding meant finding the study folder and opening the file, which
  is exactly the work the report exists to save. Worse, the per-finding
  `snippet` was captured once from the first location while a finding
  aggregating nine duplicated blocks renders nine rows — so all nine showed the
  first block's code under nine different paths and line numbers.

**Decision:**

`klew-review.json`, written by the report's **Save review** button and read by
the next run. Three states — open, in review, closed — and closing requires a
reason, a name and a date, refused at load if missing, exactly as the baseline
required. Only closed comes out of the count of things to fix; in review does
not, because a count that could be driven to zero by saying "I am looking at
it" measures nothing.

Held in two places, which are not equals. The file beside the study is the
record: it is what the next run reads, what a colleague sees, and what an
inspector is shown. The browser's storage holds dispositions not yet exported,
so that closing a tab halfway through does not lose the morning's work — and
the report says so in a bar it cannot be missed in, because a reviewer must
never be looking at a decision that exists nowhere but their own browser
without being told.

`FileEntry::source` carries the text of every file a finding points at.
Every location becomes clickable, opening the file at that line; each
occurrence renders its own lines rather than the finding's first. Only files
with findings, so report size tracks the number of problems rather than the
size of the codebase; nothing at all under `--no-snippets`, which is already
the flag for a report travelling under looser controls than the code.

**Consequences:**

The count of things to fix now genuinely excludes closed findings. It did not
before: `report_summary` filtered on `kind == Problem` and nothing else, so an
accepted finding stayed in the total that `DECISIONS.md` said it was excluded
from — a documented behaviour that had never been implemented, because nothing
asserted it.

On `xyz001_study` the report grows from 1.02 MB to 1.12 MB. On a study with ten
thousand programs and findings across most of them it would be large; that is
the case `--no-snippets` exists for, and it is stated in the CLI help rather
than guessed at with a size cap nobody could predict.

A consumer reading `finding.acceptance` breaks. Acceptable: reports are
regenerated from source, never migrated, and the field meant one of three
things the new one distinguishes.

Two things were found by opening the report and clicking the buttons, which
no test had covered. The controls used `window.prompt`, which a sandboxed
frame and some browser policies suppress outright — and a suppressed prompt
returns null, which is indistinguishable from Cancel, so the button did
nothing and said nothing. Asked in the row now, with the refusals shown beside
the field rather than in a dialog. And Save review wrote back only the
dispositions attached to findings in this run, so a save made after a run with
a rule switched off would have handed back a file with every decision about it
deleted; `AuditResult::reviews_unmatched` carries them through so the report
can write the record whole.

What this does **not** change: Klew still has no memory of previous runs (D041).

Superseded in part by D045: the file it describes is now carried inside the
report rather than kept beside the study.
The review file is a decision a person recorded, in version control, next to
the code — not a cache of what the tool said last time.

---

## D045 — the report holds its own review, and says how much it read

**Status:** accepted

**Schema:** 0.6.0 — additive. `ConfigSnapshot` gains `scan`.

**Context:** two objections to D044, both right.

- **The review file should not exist for the user.** A statistical programmer
  opens a report, works through it and hands it on. P21 gives them one file;
  D044 gave them a report *and* a JSON to keep beside the study, remember to
  send, and not lose. Writing a blank one at audit time would have been worse
  than useless: a browser saves into Downloads, so the copy the next run reads
  would be the empty one.
- **Detection cannot be trusted to find the folders.** Every study is laid out
  differently — logs in three places, programs under four — so a guess is a
  guess, and a tool that quietly audits the wrong folders is worse than one
  that asks.

**Decision:**

The report carries its review in a `klew-review` block beside the data, and
rewrites that block when it is saved. Everything drawn goes inside `#app`, so
saving is: empty `#app`, serialise the document, hand back the bytes. What
comes out is a report that opens and draws itself again — one artifact, 22 KB
larger than the one that went in. `klew audit` reads the decisions back out of
it: `--review <file>`, or the `audit.html` already in the output folder, so
re-running never loses a decision and no overwrite warning is needed.

`klew-review.json` stays as the format and as a fallback for a team that would
rather keep it in version control. Nothing writes one.

Two scan modes, because there are two honest answers and no way to guess
between them. `mode = "everything"`, the default, reads every `.sas` under the
root: nothing is missed, an archive folder and a vendor drop come in with it,
and the run says how many files it took in so the noise is accounted for.
`mode = "declared"` reads only the folders `[layout]` names and reports how
many `.sas` files it left outside them, because "we did not look there" is a
fact about an audit and belongs in it. A typo in the mode fails the run.

**Consequences:**

Found while testing this rather than by reasoning about it: a comment in
`app.js` containing a literal closing script tag ended the inline block. The
browser drew the remaining 170 KB of JavaScript as text on the page, threw
nothing and logged nothing. The data blocks had been escaped since the first
report and the viewer source never was; both are now.

The test for it counts opening tags against closing ones. The obvious test —
walk each block, assert it contains no closing tag — can never fail, because
the block is *defined* as ending at the first one. It was written that way
first, passed against the live bug, and had to be rewritten.

The exe this is all for does not exist yet. What it needs from Klew now does:
point at a folder, show the report, let the reviewer work inside it.

---

## D046 — a window in front of the audit, and one audit behind both

**Superseded in part by D047.** The Win32 screen and the browser hand-off
lasted one review: opening the report in another application and downloading a
copy on Save were both rejected, and both followed from not embedding a
browser.

**Status:** accepted

**Context:** the tool was a command line, and its users are statistical
programmers on Citrix. A line like `klew audit S:\studies\xyz001 --logs ...` is
not the shape of a thing they will run.

**Decision:**

`klew-app`, a Win32 welcome screen, built as `klew-desktop.exe`. Plain native
controls: one static 2.9 MB binary, no runtime, no admin rights, no GPU.

**No embedded browser.** Showing the report in the same window means WebView2,
which is absent on some locked-down images and needs admin rights to install —
the exact failure C2 exists to prevent, and one that would appear on the machine
that matters rather than on the machine it was built on. The report opens in
whatever browser is already there.

**The folder table is the screen.** Detection fills it in and says that it
guessed; the user corrects roles, adds folders and removes them; what they
confirm is written to `klew.toml`, so the second audit of a study does not guess
again. An existing `klew.toml` is never overwritten — it holds thresholds and
suppressions this screen knows nothing about.

**One audit behind both front ends.** `klew_cli::pipeline` runs a study from
folder to written report, and the terminal and the window both call it. Two
front ends that audited differently would be indefensible in a regulated
setting. Progress goes through a `say` callback — stderr on one side, the status
line on the other, the same words because they are written once.

**Consequences:**

`ARCHITECTURE.md` said nothing depends on `klew-cli`. Now one thing does, on one
module of it. The rule it was protecting — no analysis logic inside a binary
where no test can reach it — is exactly why `pipeline` is a library module and
not a longer `main`.

Six crates added, all Win32 plumbing: bitflags, lazy_static, muldiv,
newline-converter, stretch, winapi. `cargo tree` stays clean of networking.

**What is not verified: nobody has clicked the buttons.** The five things
testable without a screen are — the `klew.toml` the screen writes is read back
by the real config loader, an existing one survives untouched, the logs folder
is found under any of its usual names, and every role has its own label. The
window has been launched and stays up. What it *looks* like has been checked by
reading the layout, which this project's own history says is the weakest kind
of checking there is.

---

## D047 — one window, and the app writes the file

**Superseded by D049.** The embedded browser lasted one session: Export closed
the application, and the fourteen lockfile advisories were all there to support
a platform this tool does not ship on.

**Status:** accepted, supersedes the Win32 half of D046

**Context:** D046 avoided WebView2 on the grounds that a missing runtime opens
a blank window on a locked-down machine. The cost of avoiding it was two things
that were rejected on sight:

- **The report opened in another application.** A user pressed Audit and their
  browser came to the front. Nobody described that as one tool.
- **Save downloaded a copy.** A page in a browser cannot write over the file it
  was opened from — the best it can do is download, which lands in Downloads as
  `audit (1).html`, which is not the file the next run reads. So the review
  that D045 put *inside* the report could not get back into the report.

Both followed from the same choice, and the caution was worth less than it
cost: WebView2 ships with Edge on current Windows, and it is present on this
machine.

**Decision:**

The window is a WebView2, via `wry` and `tao`. The welcome screen is HTML in
that window, the report loads in the same window when the audit finishes, and
**Save writes the report in place** — the page hands its bytes to the process
over IPC and the process writes them where the report already lives. No
download, no second copy, nothing in Downloads for the next run to miss.

The welcome screen being HTML is also what makes it possible to design: it uses
the report's tokens, so the two screens look like one product. Native controls
could not be made to.

Where WebView2 is genuinely absent the app says so and points at
`klew audit <folder>`, rather than opening a blank window.

**Consequences:**

109 crates instead of 6. That is the price of a webview and it is worth
recording plainly; `cargo tree` stays clean of networking, which is the
constraint that actually matters (C1).

GitHub raised two advisories against the lockfile within the hour. Fourteen
crates are flagged in total and **none of them is compiled into the Windows
binary**: twelve are the retired GTK3 bindings, and they are in `Cargo.lock`
only because Cargo resolves every target and `wry` supports Linux too. They
are listed in `.cargo/audit.toml` with that reason, and `scripts/shipped-crates.sh`
checks the claim rather than asserting it — it exits non-zero the moment a
flagged crate enters the Windows build, which is the point at which the ignore
list stops being defensible and the dependency has to go.

The first version of that script read the ignore list it was meant to be
checking and reported one flagged crate instead of fourteen. It now audits a
copy of the lockfile from a scratch directory, where the config cannot be seen.

Everything crossing into `evaluate_script` goes through one escaper, because a
study folder is named by somebody else and a quote in a path would otherwise
end the string literal and run what followed it. Tested with a hostile path.

The first version of that test asserted no `"` appeared inside the literal at
all, which fails on correctly escaped input — it was asserting the wrong thing
and it caught itself. It now asserts what the requirement actually is: the
literal ends where it is meant to end.

---

## D048 — a decision belongs to an occurrence, not to a finding

**Status:** accepted

**Schema:** 0.6.0 — additive. `FindingInstance` gains `key` and `review`.

**Context:** three things reported after using the app, all fair.

- **Closing one row closed every row.** D044 put the disposition on the
  finding, and a finding aggregates occurrences. Nine duplicated blocks live
  in nine files, are fixed by different people on different days, and one
  decision covering all nine is not a decision anybody made. The comment in
  the code even described this as deliberate.
- **Save did not say where it saved.** The bar simply disappeared. A save that
  does not name the file it wrote is indistinguishable from one that did
  nothing.
- **No way to put the report anywhere else.** The run wrote beside the study
  and that was the end of it.

**Decision:**

Every occurrence carries its own key and its own disposition. A finding is
closed only when all of its occurrences are — eight of nine closed is still
one thing to fix, and a count that dropped it would be reporting work that was
not done.

The occurrence key can contain a line number, unlike `Finding::key`, because
for some rules nothing else tells two occurrences apart: two duplicated blocks
in one file differ by their line and by nothing else. The cost is that editing
above one loses its disposition. That is the right way round — the block moved,
so the decision is worth making again — and it is written down rather than
discovered.

Save names the file it wrote, in full, and the message stays until dismissed.
**Export a copy…** writes the report wherever the reader chooses, leaving the
original where the next run will find it. The welcome screen gained a step for
where the report goes, defaulting to the study folder.

**Consequences:**

Verified by clicking: setting one row of a 27-occurrence finding leaves the
other 26 open. Before this change all 27 moved together.

---

## D049 — the application is the reviewer; the report is what you send

**Status:** superseded by D050, within the same session. The actual workflow
opens the report in a real browser and reviews there, which a native list
cannot substitute for — the report has six menus of content and this native
screen covered a fifth of one of them. Kept as the record of why a native
review screen was tried, and what it cost to build and then remove.

**Context:** the embedded browser lasted one session. Export closed the
application outright, Edge was described as buggy and problematic, and the
lockfile carried fourteen advisories that existed only to support a platform
this tool does not ship on.

The likely cause of the crash is worth recording even though it is now moot:
the page handed the whole report — 1.26 MB — across the IPC channel as one
string and then opened a modal file dialog from inside the webview's own
callback. Either is enough to take the process down, and the design was wrong
anyway: the process already holds the audit and can write the report itself.

**Decision:**

No embedded browser, and no HTML engine of any kind. There is no small, safe,
embeddable renderer to swap in — the field is WebView2, Chromium at 150 MB, or
a commercial engine with a licence fee — so the answer is not to render HTML in
the application at all.

The window shows the findings natively: a list of every occurrence with
severity, status, check, where, and what; the detail and the SAS source beside
it; Open, In review and Closed on the selection. The review lives here.

The HTML report is still written on every run and still carries the decisions.
It is now the thing you **send** — to QA, to the TMF, to somebody without Klew
— rather than the thing you work in. That split is what let the browser go.

**Consequences:**

The lockfile went from 348 crates to 86, the Windows build from 109 to 42, and
`cargo audit` from fourteen advisories to **none**. `.cargo/audit.toml` was
deleted rather than kept: an ignore list that excuses nothing is worse than no
file, because the next person assumes it is load-bearing.

The exe is 3.0 MB and holds 16 MB of memory with a study open. It survives
`taskkill /F /IM msedgewebview2.exe`, which is the blunt way of proving there
is no browser in it.

What is decided lives in `rows.rs` and `review.rs`, which have no window in
them and carry 15 tests — every occurrence gets a row, the worst is first, a
close without a reason is refused, one occurrence does not disturb its
siblings. What is left in `ui.rs` is placement and wiring, which no test can
check and which needs somebody to look at it.

---

## D050 — a loopback server, alive only while the window is

**Status:** accepted, supersedes D049

**Context:** the native review screen was rejected — the report is six menus
of content and the screen replicated a fifth of one — for the workflow
actually wanted: open the exe, set the study up, audit, and hand the finished
report to a real browser to review, save, and pick up again tomorrow.

That collided with something settled in D047 and never actually solved: a page
a browser opens from `file://` is an *opaque origin*, and browsers forbid
opaque origins from writing to disk. The most such a page can do is
*download* a copy, which lands in the Downloads folder and is not the file
beside the study — so a decision made there needs a second step to get where
the next run looks for it, or it needs somewhere else to land it.

Two shapes were on the table. Move review into the app and leave the HTML
read-only — tried, D049, wrong scope for what a report actually is. Or serve
the report from `127.0.0.1` instead of `file://`, which turns the same page
into an ordinary origin that can hand its decisions back over the wire.

Asked directly: if the report is only reachable at a localhost URL, how does
somebody open it tomorrow by double-clicking the file, with Klew not running?
Answer: they can, and it reads exactly as it does today — every disposition
already recorded, right there in the HTML, because the report still carries
its own review (D045). What a `file://` open cannot do is *change* one in
place. To do that, open Klew and press **Open the report**; it serves the same
file from a loopback port for as long as the window stays open, and Save
writes straight back into the folder.

**Decision:**

`server.rs`: `std::net`, no crate, bound to `127.0.0.1` explicitly and never
`0.0.0.0`, port `0` so the operating system hands out a free one and two
copies of Klew never collide, alive only for the life of the window. Every
request — including the page itself — must carry a token generated at
startup from `RtlGenRandom`, or it is refused with 403. `GET` serves a file
from the report's own folder and nowhere above it. What `POST /save` did is
superseded by D051 — the save protocol below is what ships.

This is a deviation from `CONSTRAINTS.md` C1 — "no network calls, ever" — and
it is recorded as one rather than argued away. What makes it defensible: it
listens, it does not connect anywhere; the address is loopback-only, checked
at the OS level during this work (`netstat` showed `127.0.0.1:PORT`, not
`0.0.0.0`); the token stops another program on the same machine from reading a
study's source or overwriting a report by guessing a port; and it exists only
while the window is open, gone the moment it closes. Nothing this tool does
crosses the machine's boundary, which is the property C1 exists to protect —
the letter of the rule bends, the reason behind it does not.

**Consequences:**

The report went back to being purely HTML, read by whatever browser the
machine already has — the native findings list, `rows.rs`, and the review
module built for D049 are gone. `viewer/app.js` gained `localServer()`, which
checks the page's own origin and a token in the URL before ever assuming a
server is listening — a report copied elsewhere and opened cold from disk must
fall back to downloading a copy, not fail trying to reach a process that is
not there.

Verified against the real binary, not simulated: the compiled exe was launched
and `netstat` showed the loopback bind at the OS level; a request with no
token and one with the wrong token both came back 403 and left the file on
disk untouched; a `POST /save` against the running server rewrote the actual
stamped report — `audit_2026-08-06_1209.html` — with a real decision, and the
JSON beside it changed too. Two debug hooks were added to make this possible
without a way to script the native folder-choose dialog, and both were removed
before anything was committed.

Directory traversal is blocked by resolving both the requested path and the
report's folder with `canonicalize` and checking one starts with the other,
covered by a test that writes a real file next to the report and one outside
it. Client-side URL normalisation meant this could not be proven end-to-end
against the live server with an ordinary HTTP client — a browser or
`Invoke-WebRequest` collapses `..` before the request is even sent — which is
itself evidence the browsers this ships to already close most of that door;
the unit test is what stands behind the rest of it.

---

## D051 — the page sends the file it built, not a diff of it

**Status:** accepted, supersedes the save protocol in D050

**Context:** D050's `POST /save` sent only the session's decisions — a few KB
— and `save.rs` rebuilt the report by applying them to the `AuditResult` this
process held in memory, calling `klew_report::render_html`/`render_json` to
produce the bytes actually written. That meant two independent things had to
agree on what a saved review looks like: `save.rs::apply` in Rust, and
`reportBytes()` in `app.js`, which already builds the exact same document for
Export by patching the DOM and re-serialising it. The rule this whole feature
exists to serve — "the report shows what is written in it and nothing else" —
was being enforced twice, by two pieces of code that could drift.

They had already drifted once: `reportBytes()`'s Export copy and the
server's post-save copy were built from different code paths and nothing
would have caught them producing different bytes for the same review.

**Decision:** the page sends the whole file. `reportBytes()` (already built
for Export) is what Save `PUT`s to `{origin}/{reportName}?t={token}`; a new
`reportJSON()` does the equivalent for the sidecar, patching a clone of
`window.KLEW_DATA` — which is exactly the object `audit.json` serialises,
since `klew-report/src/html.rs` inlines `serde_json::to_string(audit)`
verbatim — and `PUT`s it to `{origin}/{jsonName}?t={token}`. `server.rs` no
longer holds an `AuditResult` at all; `Shared` shrank to the report path.
`save_file` in `server.rs` is the write half of `serve_file`: resolve the
path inside the report's folder, the same `inside()` guard `GET` already
uses, write the bytes it was given. No parsing, no rebuilding, no second copy
of the review schema on the Rust side.

**Consequences:** `save.rs` is deleted — there is nothing left in it once the
rebuild is gone. `stamp::today()` went with it; nothing else called it, since
the `date` a decision carries has always been stamped by the page's own
`today()`, not the server's. `app.js` lost `decisionsForApp()` and gained
`reportJSON()`, `jsonName()`, and `putFile()`. Two PUTs happen per save
(`.html` then `.json`); if the JSON one fails the HTML has already saved, and
the page says so rather than claiming the whole save failed — a stale sidecar
next to a correct report is a smaller problem than losing the reviewer's
newly-closed findings.

The wire protocol changed enough to be worth proving over a real socket, not
just by calling `save_file` directly: `server.rs` gained a test that starts
the real listener, connects over TCP, and sends a raw `PUT` with a
`Content-Length` header exactly as a browser would, then reads the file back
off disk. A wrong-token `PUT` on the same live server is asserted to leave
the file untouched.

---

## D052 — the desktop app is deleted, not rewritten a fourth time

**Status:** accepted

**Context:** D044 through D051 are eight entries tracking one front end
through four incompatible shapes — native Win32 controls, a WebView2 host for
the whole report, a native review screen next to the report, and finally a
setup-only window with a loopback server so the report could save itself back
into the study folder. Each rewrite fixed the problem the previous one hit and
produced a new one: WebView2 crashed on export; the native review screen
covered a sixth of what the report actually needed to show; the loopback
server made Save depend on Klew still running, which nobody using the report
day-to-day was going to remember or want. The last gap, reported directly:
open the report by double-clicking it — the ordinary way to reopen a file
you were just working in — make another change, press Save, and it downloads
a copy instead of writing back, because a `file://` page is barred from
writing to disk and there was no way to resume an existing report through
Klew without re-running the whole audit into a new, differently-named file.

That is not one bug to patch. It is the fourth time this front end's shape
turned out to be wrong for the workflow once it met real use, and each
attempt cost a full rewrite of the window, the IPC surface, and often
`viewer/app.js`'s save path along with it. Patching it a fifth time would be
building on the same unstated assumption that produced the first four misses:
that the window's shape could be designed before anyone had used a report day
over day.

**Decision:** delete `crates/klew-app` and `viewer/welcome.html` outright.
`klew audit` — the CLI — is the whole shipped product. It already has
everything the desktop app's save story needed and never used: `--review-from`,
and reading the newest report in the output folder automatically when that
flag is not given (`pipeline::newest_report`). A reviewer runs the audit,
opens the HTML from disk, dispositions findings, and downloads the result —
Save and Export are now the same action, because there is no process on the
machine that could make them different. Feeding that download back in with
`--review-from` (or just leaving it where the study's reports already live)
is the entire "continue tomorrow" story, and it was true before any desktop
app existed.

**Consequences:** `viewer/app.js` lost `localServer()`, `putFile()`,
`jsonName()`, and `reportJSON()` — all of it existed to talk to a server that
no longer ships. `saveReport()` is a download, same as `exportReport()`,
differing only in that Save marks this session's dispositions as the ones now
on disk. The workspace lost `wry`, `tao`, `rfd`, and the `winapi` shellapi/
ntsecapi features along with it — those were `klew-app`-only dependencies, so
`cargo tree` gets smaller and the dependabot alerts tied to them go with the
crate. `CONSTRAINTS.md` C1 goes back to unqualified: nothing shipped binds a
socket.

D044 through D051 are left as written, not deleted or rewritten to read as if
this were planned — they are the record of four real designs, what each one
got right, and specifically what broke it. The next desktop app, whenever it
is designed, starts by reading that record and this entry, not by re-running
the same instinct that produced the first one.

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
