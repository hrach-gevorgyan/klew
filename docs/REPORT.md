# THE REPORT

What `audit.html` shows, and where each part comes from in `audit.json`.

Five menus, and a sixth screen linked from the footer. Menus link to each other
rather than repeating the same facts. Change this document first, then the
viewer, not the other way round.

The report is read-only. Review happens in `audit.xlsx` (D053).

---

## Issues & fixes

*What do I do, in what order?*

Every check that ran, grouped by severity, including the ones that found
nothing: "no dataset is written by two programs" is a claim somebody signs. Open
a check to see one row per occurrence, with the file, the line, the code or log
line itself, and what to do.

Source: `checks[]`, `findings[]`.

## Traceability

*Where did a number come from, and what moves if something changes?*

| Section | Shows | Source |
|---|---|---|
| The pipeline | Collected → SDTM → ADaM → results. Hover to light one path; a dashed line is a link Klew could not verify | `entities[].stage`, `edges[]` |
| Where each result comes from | Inputs → program → output, source first, with the break shown in the step where it happens | `deliverables[].steps` |
| Where the data comes from | Datasets read here and built nowhere here | TRACE004 |
| If this changes, what has to run again | Pick a dataset: programs to re-run, results that could move | `impact[]` |
| The things with the widest reach | The ten datasets and macros most of the study depends on | `impact[]`, `edges[]` |

## Codebase health

*Can somebody keep working on this?*

| Section | Shows | Source |
|---|---|---|
| Every program, measured | Lines, branches, comments, nesting, readers, names built at run time | `entities[].metrics` |
| Duplicated code | Exact copies and where they are. DUP001 on the worklist also finds renamed copies | `clones[]` |
| What kind of work this study does | How many of each step: `DATA`, `PROC SQL`, … | `metrics.step_census` |

## Inventory

*What is actually here?*

Programs (role, what each writes, whether it left a log), macros (arguments,
where defined, how often called), formats (value counts, conflicting
definitions), macro variables, and libraries (path, where assigned).

Source: `entities[]`, `edges[]`, `logs[]`.

## Execution & evidence

*Did it run, and is the proof there?*

| Section | Shows | Source |
|---|---|---|
| What runs, and when | Setup, numbered build steps, outputs, QC, drivers, and what nothing runs | `run_order.bands` |
| Independent checking | Each dataset, what built it, what checked it, and whether the comparison was fair | `qc_coverage[]`, `comparisons[]` |
| Are the checks independent? | How much code each QC program shares with its target | `independence[]` |
| Run logs | Errors, warnings and notes, with the lines | `logs[]` |
| What the run produced | Files on disk, empty files, files no program creates | `artifacts[]`, RUN007 |

Programs in the same numbered step do not depend on each other. Their order
within the step means nothing.

## Run details

Linked from the footer, not the menu bar: five menus are the study, and this is
the tool describing its own run. When it ran, over what code, which thresholds
it used, and every rule with its id for `klew.toml`.

---

## Rules the report follows

- **No rule ids on screen**, except in Run details. A check has a name.
- **No number without a sentence** saying what it counts.
- **It opens offline.** No external script, font or image.
- **It never claims a check passed when it did not run.** The reason it was
  skipped is shown instead.
- **Two files with the same name show their full paths.**
