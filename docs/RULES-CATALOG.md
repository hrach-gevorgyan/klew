# The 42 checks

What Klew looks for, why it matters, and what it deliberately leaves alone.

| Severity | Means |
|---|---|
| **Critical** | The deliverable is wrong, missing, or cannot be shown to be right |
| **High** | Easy to miss while programming, and it reaches the output |
| **Medium** | May reach the output, or weakens the checking around it |
| **Low** | Makes the code harder to keep |
| **Info** | Worth knowing. Often nothing is wrong |

A check marked *limit* is not a defect in the code. It is something Klew could not
follow, shown so you know where its answers stop.

**Jump to:** [Deliverables and data](#deliverables-and-data) ·
[QC](#qc) · [Did it run?](#did-it-run) · [Tracing](#tracing) ·
[Formats and settings](#formats-and-settings) · [Upkeep](#upkeep) ·
[Changing a check](#changing-a-check)

---

## Deliverables and data

### SAFE002 — Same dataset created by two programs
**Critical.** Which version survives depends on which program ran last, and
nothing in either file says so.
*Leaves alone:* `WORK` datasets.

### HARD003 — USUBJID hardcoded in the code
**Critical.** A value in the output that no query or listing can explain, because
the code put it there. It applies to every run after the one it was meant for.
*Leaves alone:* a macro variable (`where usubjid = "&subject"`), building the
identifier, and testing for missing.

### RISK006 — Program ran before the dataset it reads was created
**Critical.** A driver includes a program before the one that builds its data. The
dangerous case is the run that succeeds, on data left over from last time.
*Needs:* a driver, meaning a program that includes at least two others and creates
no data. Without one it says "not run", never "pass".

### SAFE001 — DATA and SET name the same dataset
**High.** `data sdtm.ae; set sdtm.ae;` destroys its own input. There is no earlier
version to compare with.
*Leaves alone:* the same pattern in `WORK`, which is ordinary.

### SAFE010 — MERGE without BY, or SQL join with no condition
**High.** SAS joins record 1 to record 1 and record 2 to record 2. That is right
only if both sides have the same rows in the same order, and nothing checks.
*Leaves alone:* a comma join with a `WHERE`, and `CROSS JOIN`, which asks for it on
purpose.

### SAFE021 — Dataset read at the top and rebuilt lower down in the same program
**High.** The read gets whatever the last run left behind. The first run fails, and
every run after it quietly uses old numbers.

### SAFE011 — MERGE with no IN= to test which side a record came from
**Low.** A subject in only one input still produces a row, and nothing says whether
that was meant.
*Leaves alone:* a merge where at least one side has `IN=`.

### SAFE020 — Step uses the last dataset created instead of naming one
**Low.** `set;` or `proc sort;` with no dataset works until somebody inserts a step
above it.

---

## QC

### QC010 — QC program is a copy of the production program
**High.** Double programming proves something only if the two were written
separately. A copy carries the same mistake on both sides, so the comparison
passes.
*How:* the share of code the two have in common after names and spacing are
normalised. Reported from 25%, and High from 50%. It asks for a look and accuses
nobody: shared headers and setup are real.

### QC020 — PROC COMPARE narrowed by CRITERION, METHOD, ID or KEEP/DROP
**High.** Each of these takes something out of the comparison: a tolerance accepts
values that differ, an `ID` can hide a missing row, `KEEP=` skips variables.
Without `LISTALL`, a failure does not say what differed. All have fair uses, so the
question is whether this one was chosen or inherited.

### RUN002 — PROC COMPARE with no .lst saved
**High.** The listing is where the comparison says what it found. Without it, "QC
passed" rests on somebody's memory.

---

## Did it run?

These read the files around the code. **They stay silent, and say so, when Klew is
shown no log or output folder.** Silence is never reported as a pass.

### LOG001 — ERROR, WARNING or bad NOTE in the log
**Critical.** Includes the notes SAS plays down: a variable read before it was set,
a many-to-many merge, missing values generated, a character value converted to a
number. Each is how a program gives a wrong answer while the run looks clean.
*Leaves alone:* the word "error" inside a title, and the style warning ODS prints on
every run.

### GPP021 — Log suppressed or redirected away
**Critical.** `options nonotes`, `nosource`, `errors=0`, or `proc printto log=`. The
log is the proof that a run happened.
*Leaves alone:* `nodate` and `nonumber`, and a bare `proc printto;`, which puts the
log back.

### RUN004 — Output file is 0 KB
**Critical.** A step died before it wrote anything. The file is there, so every check
that it exists passes.

### RUN006 — Output named in the code is not in the output folder
**Critical.** A program writes it and it is not there. This is the gap nobody sees
until a reviewer asks for the table by number.
*Leaves alone:* a different file extension, and names Klew could not work out.

### RUN001 — No .log for this program
**High.** It never ran, or it ran somewhere the log was not kept. From outside those
look the same.
*Leaves alone:* setup files and macro libraries, which are included, not run.

### RUN003 — .log with no matching program
**Medium.** Usually a renamed program whose old log stayed behind. The folder looks
complete and is not.

### LOG003 — NOTEs in the log worth reading
**Info.** A dataset with no observations, duplicates removed, a variable
overwritten, a length defaulted to 200. Usually fine.

### RUN007 — File on disk that no program creates
**Info**, *limit.* A figure drawn by hand and a table whose program was deleted look
the same from here, so this asks instead of guessing.

---

## Tracing

### TRACE001 — Dataset name comes from a macro variable, not the code
**High**, *limit.* The name exists only while the job runs, so the trail stops here.
The code is usually right. The point is to know about the gap before an inspector
does.
*Leaves alone:* a macro's own parameters.

### TRACE006 — %INCLUDE of a file that is not in this study
**High.** The include points inside the study and the file is missing, so the program
cannot run as it stands.
*Leaves alone:* paths with a macro variable, which Klew cannot call missing.

### TRACE002 — %INCLUDE from outside the study folder
**Medium.** Code somebody else owns can change under a locked study.

### TRACE003 — Macro called but not defined in this study
**Medium.** It comes from a library Klew was not shown.
*Leaves alone:* macros built into SAS.

### TRACE005 — The program writes SAS code and then runs it
**Medium**, *limit.* `call execute` builds steps from data, so what they read and
write is not in the source. A sensible technique, and one Klew cannot see through.
*Leaves alone:* `execute (...) by oracle`, which is a database command.

### RISK005 — Unclosed quote or comment, so the rest of the file was not read
**Medium**, *limit.* A program with no findings because it was never read must not
look like a clean one.

### TRACE004 — Datasets read from outside this study (raw, transfer, another area)
**Info**, *limit.* What the study takes as given. Every trail ends at one of these.

---

## Formats and settings

### FMT001 — Same format name defined twice with different values
**Medium.** What a table says depends on which definition ran last. Each file looks
right on its own.
*Leaves alone:* two identical definitions.

### GPP020 — OPTIONS settings differ between programs
**Medium.** `OPTIONS` stays in force for everything that runs afterwards, so two
programs that disagree make the output depend on the order.

### FMT002 — Format used but never defined in this study
**Info**, *limit.* It lives in a shared catalogue. Whoever owns that can change what
your tables say.

---

## Upkeep

### HARD001 — Hardcoded path (C:\, \\server) in the code
**High.** The most common reason a study will not run on another machine.
*Leaves alone:* setup programs, where paths belong, and paths built from one root.

### DUP001 — The same code in more than one place (exact or renamed)
**Medium.** Somebody will fix one copy and not the other.
*Starts at:* 50 tokens for an exact copy, 120 when only the names differ.

### RISK001 — Macro or dataset many programs depend on
**Medium.** One mistake here reaches everything that uses it.
*Starts at:* 10 dependents. *Leaves alone:* `ADSL`, which every study leans on.

### RISK003 — Two programs that %include each other
**Medium.** Neither can come first.

### DOC001 — No header comment in the program
**Medium.** Nothing in the first 20 lines says what it is for.

### DEAD001 — Macro defined but never called
**Low.** Left over, or called in a way Klew cannot see.

### DEAD004 — Program nothing calls and nothing runs
**Low.** Left over, or a deliverable quietly missing from the production run.
*Needs:* a driver.

### RISK002 — Complex program with few comments
**Low.** At least 20 branches with under 5% comments. Either alone is usually fine.

### MAINT001 — Macro with too many parameters
**Low.** More than 10.

### MAINT002 — IF/DO nesting deeper than the limit
**Low.** More than 5 levels.

### DOC002 — Macro with no header comment
**Low.** Macros of 15 lines or more.

### DOC003 — Long program with almost no comments
**Low.** At least 50 lines with under 5% comments.

### EFF001 — PROC SORT repeated with the same BY and nothing changed between
**Info.** The second sort does nothing but take time.

---

## Changing a check

Copy [`klew.toml.example`](../klew.toml.example) into the study as `klew.toml`:

```toml
[rules]
disabled = ["DOC003"]            # nothing is off by default

[rules.RISK001]
fan_in_threshold = 15
ignore_entities  = ["ADAM.ADAE"]

[rules.DUP001]
severity_override = "high"
```

The report shows the settings it ran with. A name in `ignore_entities` that matches
nothing is reported too, so a typo cannot quietly switch off nothing.

If your output names come from a spreadsheet and not from the code, switch off
`RUN006` and `RUN007`: they cannot be right for you.

Rule ids never change meaning. The reasoning behind each rule, and the
alternatives that were tried, are in [RULES-NOTES.md](RULES-NOTES.md).
