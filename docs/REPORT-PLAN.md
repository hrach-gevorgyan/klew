# REPORT PLAN

What the report shows, and where each part comes from.

Six menus, five sections or fewer in each. Everything Klew computes appears
exactly once; the menus link into each other rather than repeating.

This document exists because the report was rebuilt four times in one session
against four different descriptions of what it was for. The structure below is
the agreed one. Change it here first, then in the viewer — not the other way
round.

---

## 1 — Traceability

*Can I prove where a number came from, and what moves if something changes?*

| Section | Shows | Source |
|---|---|---|
| Chain per output | `inputs → program → output`, ordered, source first, WORK skipped | `deliverables[].steps` |
| Where the chain breaks | raw text, reason, `14_adam_adtte.sas:35`, shown *in* the step | `steps[].broken` |
| Study inputs | datasets read here and built elsewhere; raw datasets nothing reads | TRACE004, graph |
| Impact | pick a dataset → programs to rerun, outputs that move | `impact[]` |
| Dependency diagram | collected → SDTM → ADaM → results, hover to light one path | inline SVG from `entities[].stage` |

Checks: dataset names built at run time · programs that write the code they run
· code brought in from outside · shared code used but not found · study inputs ·
formats used but never defined.

## 2 — Codebase health

*Is this code in a state somebody can keep working on?*

| Section | Shows | Source |
|---|---|---|
| Every program measured | lines, decision points, comment share, nesting, used-by, unresolved names | `entities[].metrics` |
| Risk, broken down | the score **and its six components**, so it can be argued with | `metrics.risk.components` |
| Duplication | each clone group, both line ranges, size, and whether the copy is identical or renamed | DUP001 |
| What it is made of | `DATA 121 · PROC SQL 51 · PROC SORT 60 …` | `metrics.step_census` |
| Staleness | how long each involved file has gone untouched, as a clause on the row | RISK002 |

Checks: complexity against comments · stale and complex · deep nesting · too
many parameters · copied code (twice) · missing explanation (three) · settings
that differ between programs · paths that work on one machine · files that look
like programs and are not · things many programs depend on · two files that need
each other.

## 3 — Inventory

*What is actually here?*

| Section | Shows |
|---|---|
| Programs | filename, role, what it reads and writes, whether it left a log |
| Macros | name, defined at, **arguments**, call count, unused flag |
| Formats | name, defined at, **value count**, duplicate-definition warning |
| Macro variables | name, value or "set at run time", where set, where used |
| Libraries and datasets | libname → path → count; permanent against WORK; outputs |

Checks: shared code nothing calls · datasets nothing reads · programs nothing
runs · formats defined twice.

## 4 — Issues and possible fixes

*What do I do, in what order?*

One row per **occurrence**, not per rule: a card reading "11 macros nothing
calls" is a category, and eleven rows each naming a macro and its file is a
morning's work.

Each row carries what is wrong, `file:line`, the actual log line or code, what
is downstream of it, and the fix. Ranked by consequence: a number that ships may
be wrong → something that should ship is missing → a result cannot be traced →
worth doing and it can wait.

Every row can be set to Open, In review or Closed as it is read. Closing
asks for a reason and a name; Save report writes the report back out with the
decisions inside it, and the next run reads them out of that report. Closed findings stay on the page, faded
and with the reason showing — only the count drops.

Also: the checks that ran and found nothing.

All 46 checks surface here. The other menus link into this list.

## 5 — The run

*Did it run, and is the evidence there?*

| Section | Shows |
|---|---|
| Run order | Setup → build SDTM → build ADaM → outputs → QC → driver |
| QC coverage | dataset → QC program → **the PROC COMPARE options used** |
| QC independence | `30_qc_adsl vs 10_adam_adsl — 74% identical`, with the matching blocks |
| Logs | per log: errors, warnings, notes, and a tally per pattern |
| Files on disk | outputs, logs and listings — present, missing, empty, orphaned |

Checks: the seven RUN checks · the three LOG checks · the three QC checks ·
logging switched off.

## 6 — Where Klew stopped, and the settings it ran with

**Not on the menu bar.** A muted link in the footer, carrying the number of
places the analysis ended. The five menus above are the study; this one is the
tool talking about itself, and a sixth tab of equal weight beside "Issues &
fixes" claimed it was equally worth opening. It is one click away and its
contents are still reachable by search.

| Section | Shows |
|---|---|
| Where Klew stopped | every place the analysis ends, one row each, deduplicated by line |
| This run | project, files read, Klew version, report format |
| Code identity | the hash, and what a reader can do with it |
| Numbers the checks compare against | each threshold in words, its value, the check that uses it, its name in `klew.toml`, and how to change or disable it |

**What is not here.** The study's starting inputs — `RAW.DEMOG`,
`REF.LAB_RANGES` — are in Traceability under *Where the data comes from*. They
are literal names Klew read without difficulty that simply have no producer
inside the codebase, which is where the study begins rather than where the tool
gave up. Twenty-one of them filed under "what Klew could not follow" made
ordinary facts look like failures.

**Parse notes are rows, not a category count.** A table reading
`unknown construct — 24` names a Rust enum. The messages underneath it say
which reference could not be resolved, and those are what is listed.

---

## Gaps between this plan and what the model exports

Each is "already computed, not exported" rather than new analysis.

1. ~~**Macro signatures.**~~ Closed. `Entity.params` carries them as written:
   `%bign(ds=, where=, trtvar=, out=)`. A trailing `=` marks a keyword
   parameter and its absence a positional one.
2. ~~**Format values.**~~ Closed. `Entity.value_count`, counted as `=` signs in
   the `value` statement.
3. ~~**PROC COMPARE options per QC pair.**~~ Closed. `comparisons[]`, with an
   `exact` flag — `listall` and `allobs` change what is printed, never what
   counts as equal, so they do not make a comparison inexact.
4. ~~**QC independence share.**~~ Closed. `independence[]`, exported for every
   pair rather than only those over QC010's threshold: a table showing 74%
   beside one program and nothing beside the others reads as though the others
   were never measured.
5. ~~**Clone pairs.**~~ Closed. `clones[]`, every span with the line count.
6. ~~**The dependency diagram.**~~ Closed. Drawn as inline SVG in the
   Traceability menu: four columns by stage, barycentre ordering to keep the
   lines readable, hover to light one path. Not a diagram library — the report
   has to open with the network off, and every mermaid-style renderer wants a
   CDN. `klew graph` still emits mermaid for anyone who wants it elsewhere.

All six are closed and the six menus are built.
