# RULES CATALOG

Every finding Klew can produce. Rule IDs are permanent — once published, an ID never changes meaning, because users will filter and suppress by ID.

**Categories:** Maintainability, Risk, Efficiency, Traceability, Documentation

**Kinds:** every rule is a `Problem` or a `Limitation` (D013). A Problem is
something to fix; a Limitation is something Klew could not follow. Limitations
are shown in their own section of the report with no severity badge, because
listing "I could not resolve this name" beside "this path will break on another
machine" is what made the first report unreadable. Unless a rule below says
otherwise, it is a Problem.

**Every Problem owes a remedy.** The `remedy` field says what to do, in the
words a clinical programmer would use. A rule whose author cannot say what to
do about it has not yet established that it is worth reporting — that is the
test to apply before adding one, not a field to fill in afterwards.

**How a finding is written** (D026). Three lines: the title says what, `detail`
says what and why in under forty words, `remedy` says what to do. No first
person — the finding is about the code, not about the tool. Paths and macro
names are shown as written; dataset names stay normalised, because `ADAM.ADSL`
is how a dataset appears in a spec. Explain a concept once, not on every card.

**Findings aggregate into cards** (D022). Each rule declares an `Aggregation`:
`PerFile` for findings inside a file, `PerRule` for findings about whole files,
`None` where every occurrence is its own decision. The registry does the
merging, so the shape is the same for every rule. A rule that aggregates also
supplies `thing()` — the **plural** noun phrase a card counts ("hardcoded
paths", "macros nothing calls") — and its `detail` must describe the kind of
problem rather than one occurrence, because the card may stand for fourteen.

---

## Traceability

### TRACE001 — Dataset name comes from a macro variable, not the code
**Kind:** Limitation
**Severity:** High
**Detects:** A dataset name that could not be statically resolved, so lineage through it cannot be verified.
**Evidence:** raw text, `UnresolvableReason`, span
**Why it matters:** If a regulator asks how a deliverable was derived and part of the chain is dynamic, that gap should be known in advance, not discovered during inspection.
**Not reported inside a macro body:** A macro parameter used in the macro that declares it is not a lineage gap. `%macro sortu(data=, out=); proc sort data=&data out=&out; run; %mend;` is what a macro *is* — the name is unknown there because the code is generic, and the question is answered at each call site. abc001 reported twenty-two of these against one real gap; a card that is 96% correct code teaches a reader to skip it, and the real one goes with it.
**Why it is not a defect:** The code is almost always correct — a name built by `call symput` is ordinary SAS, not a mistake. It was originally High severity, which put six unfixable items at the top of the first report and taught the reader to distrust the list. The one reason worth acting on is `UnknownMacroVariable`, where the variable is never assigned anywhere and the name may be a typo; the remedy text says so and stays quiet for the rest.

### TRACE002 — %INCLUDE from outside the study folder
**Severity:** Medium
**Detects:** `%include` resolving to a path outside the scanned root.
**Why it matters:** The study depends on code that isn't versioned or reviewed with it. A shared corporate macro library changing underneath a locked study is a real reproducibility risk.

### TRACE003 — Macro called but not defined in this study
**Severity:** Medium
**Detects:** `%name(...)` where `name` is not defined anywhere in the project.
**Note:** Distinguish from SAS built-in macro functions (`%sysfunc`, `%eval`, `%upcase`, `%str`, `%nrstr`, `%scan`, `%substr`, `%index`, `%length`, `%sysevalf`, `%symexist`) — maintain a built-in list and exclude them.

### TRACE004 — Datasets read from outside this study (raw, transfer, another area)
**Kind:** Limitation
**Severity:** Info
**Detects:** A dataset consumed but never produced inside the project.
**Why it matters:** It answers "what does this study take as given", which is worth being able to answer quickly. It is not a defect and never was — it is a statement of the project's input boundary. Presented as a finding titled "enters the project from outside" it read as jargon and was the largest group in the first report.

---

### TRACE005 — The program writes SAS code and then runs it
**Kind:** Limitation
**Severity:** Medium
**Detects:** `call execute(...)` or `dosubl(...)`.
**Evidence:** the program, which form, how many occurrences
**Why it matters:** The steps run are assembled from data while the program
runs, so what it reads and writes is not in the source and cannot be. Klew
reports what it could see around the generated part, and says that is what it
is doing. Staying quiet would show the program touching nothing at all, which
is the one thing that is definitely untrue.
**Why it is not a defect:** driving a build from a control table is a
deliberate, sensible technique. The remedy text says there is nothing to fix,
and points at the two things that do answer the question: the control table
that drives it, and a log from a real run.
**Near-miss:** `execute (...) by oracle;` inside `PROC SQL`. That is a
pass-through command to a database and has nothing to do with generating SAS.
Matching on the word `execute` alone would fire on every pass-through query in
every study that talks to a database, which is why the rule matches `call`
followed by `execute`.

### TRACE006 — %INCLUDE of a file that is not in this study
**Severity:** High
**Detects:** an `%include` whose path is relative to the study and matches no
file in it.
**Evidence:** the target as written, and the program that includes it
**Why it matters:** SAS stops at the include, so the program does not run. What
it was meant to produce either came from somewhere else or has not been
produced at all — and a folder that looks complete is the reason nobody
noticed.
**Why it is separate from TRACE002:** the graph interns any unmatched include
as an external file, which is honest — it is not a file Klew has — but it is
not a statement about *where* the file lives. TRACE002 read it as one and
reported `macros/does_not_exist.sas` as code from outside the study that
somebody else owns and could change. Nobody owns it. Two questions, asked of
two different people, with two different answers.
**Near-miss:** a path carrying a macro variable, such as `&root/macros/setup.sas`.
Klew cannot know where `&root` points, so it cannot say the file is absent —
claiming a program is unrunnable on the strength of a name it could not resolve
is the confident wrongness this family exists to avoid. Those stay with
TRACE002. So do absolute paths, UNC shares, drive letters, and anything
climbing out with `..`.


## Risk

### RISK001 — Macro or dataset many programs depend on
**Severity:** Medium
**Detects:** A macro or dataset with fan-in above threshold (default 10).
**Evidence:** dependent entity list, fan-in count
**Why it matters:** The clearest translation of engineering structure into business risk. "If this one macro is wrong, 23 programs produce wrong output."
**Threshold:** configurable (`RISK001.fan_in_threshold`, default 10).
**Shipped exclusion:** datasets whose member name is `ADSL`, in any library. ADSL is read by every table in every study built this way, so flagging it fires on every study on earth — and a High that always fires teaches readers to skip Highs, which then hides the ones that are real. Add other structural hubs under `[rules.RISK001] ignore_entities`.

Fan-in relative to the project's own distribution was considered instead of a fixed threshold and rejected: on `abc001_study` it selects the same entities, and it would make a finding appear or vanish because an unrelated program was added to the folder.

### RISK002 — Complex program with few comments
**Severity:** Low
**Detects:** Cyclomatic complexity above threshold (default 20) combined with comment ratio below threshold (default 0.05).
**Evidence:** the complexity and the comment ratio; each row also carries how
long the file has been untouched, where the filesystem said and where that is
a year or more.
**Why it matters:** Complex and undocumented together is the combination that makes code unmaintainable and unhandoverable. Either alone is usually fine. A program left alone for a long time on top of that has nobody currently holding it in mind.
**Why RISK004 was merged in:** it asked these same two questions with these
same two defaults and added a third — whether the file had been left alone for
a year — which made it a strict subset. One aged, branchy, uncommented program
produced a RISK002 card, a RISK004 card and a DOC003 card, at three severities.
A reader counted three problems and there was one. How long a file has been
untouched is a fact about this finding, not a second finding, so it is a clause
on the row.
**Where the date is missing:** the clause is omitted and the finding still
reports. A checkout that does not preserve modification times must cost the
clause, not the whole check — RISK004 correctly skipped in that case, because
age was its entire subject, and skipping here would hide a complex uncommented
program because the filesystem was unhelpful.

### RISK003 — Two programs that %include each other
**Severity:** Medium
**Detects:** A strongly connected component of size > 1 in the call or include graph.
**Evidence:** the cycle as an ordered entity list
**Why it matters:** Makes execution order undefined and refactoring hazardous.

### RISK005 — Unclosed quote or comment, so the rest of the file was not read
**Kind:** Limitation
**Severity:** Medium
**Detects:** A file that produced parse diagnostics severe enough that facts could not be reliably extracted.
**Why it matters:** Honest reporting of Klew's own coverage. A user must know which parts of their project weren't analysed — a program with no findings because it was never read must not look like a clean one.
**Remedy:** Points the reader at the fork that matters: if SAS runs the file happily then Klew has the bug, and if SAS complains too there is an unclosed quote or comment worth fixing.

### RISK006 — Program ran before the dataset it reads was created
**Severity:** Critical
**Detects:** A driver whose `%include` order runs a program that reads a dataset before the program that creates it, where nothing earlier in the driver creates that dataset.
**Evidence:** driver, reader and its step number, writer and its step number, dataset
**Why it matters:** The only rule that means the numbers being shipped may be wrong, which is why it is the only Critical one. A driver's include list is a hand-maintained execution order sitting next to a dependency order Klew can compute. Nobody reviews the driver — people review the programs — so a mistake there survives review. The dangerous case is not the run that fails; it is the run that succeeds because a previous run left a copy of the dataset behind, so the step uses stale data and the log says nothing.
**What makes something a driver:** it includes two or more other programs *and* creates no data of its own. Include count alone is not enough — in a well-structured study every program includes a setup file and a macro library, and counting those made every program a driver.
**False-positive guards:** a reader that also writes the dataset is skipped (Klew does not model statement order within a program well enough to judge); a dataset created by an earlier step is fine even if a later step rebuilds it; a dataset no step creates is an external input and TRACE004's business. One finding per (reader, dataset), so one misplaced program does not produce a finding per step after it.

---

## Maintainability

**It says when it could not look.** The rule needs a driver: a program with at
least two `%include`s that writes no data of its own. A study run from a shell
script, from an interactive submit, or whose driver also builds a dataset has
none — and the rule returned nothing, which the report printed as a pass. Three
of Klew's own five fixtures were being told the run order was fine by a check
that had never seen an order. It now reports as not run, with the reason.
### DUP001 — The same code in more than one place (exact or renamed)
**Severity:** Medium
**Detects:** Normalized token sequences of ≥ N tokens (default 50) appearing in more than one location.
**Evidence:** clone group ID, token count, all occurrence spans
**Size in the title:** the block's line count, because "the same ~23 lines" is recognisable in a list where "the same 187 tokens" is not.
**Tuning note:** clinical SAS has heavy boilerplate headers. Normalization must strip comments, and the threshold needs calibration against real fixtures or this rule will produce nothing but noise.

### DEAD001 — Macro defined but never called
**Severity:** Low
**Detects:** A macro definition with zero incoming `Calls` edges.
**Caveat:** may be called dynamically or from outside the project. Detail text should acknowledge this rather than asserting it's certainly dead.

### DEAD004 — Program nothing calls and nothing runs
**Severity:** Low
**Detects:** A program not reachable from any driver, directly or through anything a driver includes. Silent when the study has no driver at all — there is then nothing to be absent from, and every program would be reported.
**Evidence:** the drivers that were searched
**Why it matters:** Asked from the other side, this is "is a deliverable quietly missing from the production run?". A finished-looking program nothing runs is either an oversight or leftovers, and both are worth a minute before database lock.
**Caveat, and why this is Low:** a program can legitimately be run by hand, and a driver built on `call execute` generates its calls at run time so Klew cannot see them at all. The text says so rather than asserting the program is dead.

### HARD001 — Hardcoded path (C:\, \\server) in the code
**Severity:** High
**Detects:** Absolute filesystem paths — `C:`, `/`, `\server` — written as a
string anywhere, and written **without quotes** as the value of a `%let`.

The unquoted form was added after a probe: quoting is optional in a `%let` and
plenty of shops do not bother, so `%let outpath = /prod/studies/abc/output;` —
the single most common way a study names the machine it runs on — was
invisible to the rule that exists to find exactly that. `messy_study` had one
nobody had noticed.

The near-misses are the ordinary `%let`: a division (`num/den`), a value built
from another macro variable (`&root./listings`), and a plain word.
**Why it matters:** The single most common reason a study won't run on another machine, which directly impairs reproducibility.

### HARD003 — USUBJID hardcoded in the code
**Severity:** Critical
**Detects:** A subject identifier — `usubjid`, `subjid`, `subjectid`,
`subject`, `patid`, `patientid` — compared against a string literal in a
condition: `if`, `else if`, `where`, `until`, `while`. The `in (…)` form is
reported once per subject.
**Why Critical:** the number in the output did not come from the database.
That is not a step somebody redoes — it is a value in a submitted table that
no query, no listing and no reconciliation against the data will ever
explain, because the code put it there. It is also invisible in review: the
line reads like ordinary derivation logic and the log says nothing.

**Why it matters:** Somebody finds one subject wrong the week before a data
cut, patches it in the derivation, and the patch ships. It applies to every
run after it, whatever the raw data says by then, and nothing in the output
shows that one row was treated differently from the rest. There is no
legitimate reason for a subject identifier to appear in a study's code.

**Narrow on purpose.** HARD002 reported hardcoded *thresholds* and was removed
for its false-positive rate (D036) — "any literal in derivation logic" cannot
be made quiet. This rule stays narrow by only ever looking inside conditions.

**The near-misses, and two of them were found the hard way.** A macro variable
on the right (`where usubjid = "&subject"`) is a parameterised program;
building the identifier (`usubjid = catx("-", studyid, siteid, subjid)`) is how
every SDTM program starts; `usubjid = ""` is a test for missing. The first run
of this rule on abc001 reported six subjects, of which five were an `attrib`
label and a named `PUT` — both are `variable = "string"` and neither is a
comparison.

### MAINT001 — Macro with too many parameters
**Severity:** Low
**Detects:** Macro with more than N parameters (default 10).

### MAINT002 — IF/DO nesting deeper than the limit
**Severity:** Low
**Detects:** Nesting depth above threshold (default 5).

---

## Efficiency

### EFF001 — PROC SORT repeated with the same BY and nothing changed between
**Severity:** Info
**Detects:** The same dataset sorted twice by the same BY variables with no intervening write.
**Evidence:** dataset, both spans
**Why it matters:** Sorting is often the dominant cost in clinical SAS runtimes; this is a concrete, defensible saving.

---

## Documentation

### DOC001 — No header comment in the program
**Severity:** Medium
**Detects:** A program file with no comment block in its first N lines (default 20).

### DOC002 — Macro with no header comment
**Severity:** Low
**Detects:** A macro definition with no preceding or leading comment.

### DOC003 — Long program with almost no comments
**Severity:** Low
**Detects:** Comment ratio below threshold on a program above a minimum size.

---

### GPP020 — OPTIONS settings differ between programs
**Severity:** Medium
**Detects:** One `OPTIONS` setting given more than one value across the study.
**Evidence:** the option and every value it takes
**Why it matters:** `OPTIONS` is global and sticky — whichever program ran last is in force for everything after it. Two programs disagreeing about `MISSING=` means the character printed for a missing value depends on run order, and neither file says so.

Deliberately narrower than "options set outside setup". Klew cannot tell a setup program from any other during rule evaluation — roles are attached when the report is assembled — and guessing from the filename would fire on half of every study. A *disagreement* needs no such guess: it is wrong whichever program is the setup one.

### GPP021 — Log suppressed or redirected away
**Severity:** Critical
**Detects:** `options nonotes`, `nosource`, `nosource2`, `errors=0` — and
`proc printto log=`, which is the more complete version of the same act: an
option thins the log, a redirect removes it. The redirect was invisible to this
rule until the batch-1 review, so a study could send its entire log to a
scratch file and pass a Critical check. `messy_study` had been doing exactly
that.

A bare `proc printto;` restores the default destination and does not fire — it
is how a program *ends* a redirect, and flagging it would report the fix rather
than the fault.
**Why it matters:** The log is what proves a run happened and what it did. In a regulated setting it is the artefact an inspector asks for, and these remove part of it. `NODATE` and `NONUMBER` change page furniture rather than evidence, and do not fire — that is the near-miss.

### SAFE001 — DATA and SET name the same dataset
**Severity:** High
**Detects:** A step that reads a permanent dataset and writes the same name.
**Evidence:** the dataset
**Why it matters:** `data sdtm.ae; set sdtm.ae;` destroys its own input. There is no prior version to compare against and no way back short of re-running everything upstream — which in a locked study can mean asking for a data transfer again.

**Why High and not Critical:** the dataset can be rebuilt — it is a step
somebody redoes, not a wrong number already sitting in an output. And the
WORK form is not reported at all: `data work.ds; set work.ds; a = 1; run;` is
how a variable gets added after a merge without disturbing it, and is
ordinary.

### SAFE002 — Same dataset created by two programs
**Severity:** Critical
**Detects:** Two or more programs writing the same permanent dataset.
**Evidence:** the dataset and every writer
**Why it matters:** Which version survives depends on which program ran last, and nothing in either file says so. A rerun in a different order silently changes what ships.

### SAFE010 — MERGE without BY, or SQL join with no condition
**Severity:** High
**Detects:** `MERGE` with no `BY`, and a `PROC SQL` `FROM` listing two tables
separated by a comma with nothing relating them.

The SQL half was added after a probe showed the rule catching the merge form
and missing both SQL forms of the identical mistake — the same shape as
GPP021 knowing `options nonotes` and not `proc printto`. Most joins in a
study written this decade are SQL.

**Three near-misses, and the first is the one that matters.** A comma join
carrying a `WHERE` is an inner join and is how a great deal of correct SAS is
written. `CROSS JOIN` is the same product asked for on purpose. Commas in the
select list of a single-table query are columns.
**Why it matters:** SAS then joins record 1 to record 1, record 2 to record 2. Correct only if both inputs are already sorted identically and have exactly the same rows, and nothing checks that.

### QC010 — QC program is a copy of the production program
**Severity:** High
**Detects:** A program running `PROC COMPARE` whose code is substantially the same as a program producing a dataset it reads.
**Evidence:** both program paths and the similarity ratio
**Method:** Jaccard overlap of normalised 5-token shingles. Normalised, so renaming a variable or changing a threshold does not disguise a copy; shingles rather than a token bag, so two programs with the same vocabulary in a different order do not look alike.
**Thresholds:** `QC010.notable_ratio` (0.25), `QC010.review_ratio` (0.50), `QC010.shingle_tokens` (5).
**Why it matters:** Double programming proves something only when the two implementations are independent. Where the QC program began as a copy, `PROC COMPARE` passes because the same mistake is on both sides — and nothing else in this space looks for it.

**Always phrased as "review", never as an accusation.** Shared boilerplate is real: a house header, a libname block, the same `%include` list. The finding is a prompt to look at what the shared code actually is.

### SAFE020 — Step uses the last dataset created instead of naming one
**Severity:** Low
**Detects:** `set;` with no dataset, `proc sort;` with no `data=`, or an explicit `_LAST_`.
**Why it matters:** SAS gives the step whichever dataset the one before it created. That works until someone inserts a step above, and then it reads something else with no error. It is also what makes lineage unfollowable — Klew cannot trace a reference the code does not make.

Built on the diagnostics the extractor already emits for this, so the finding and the coverage note can never disagree about what was found.

### SAFE021 — Dataset read at the top and rebuilt lower down in the same program
**Severity:** High
**Detects:** A dataset whose first read in a program is above its first write.
**Evidence:** the dataset, both line numbers
**Why it matters:** The read gets whatever the previous run left behind. The first run fails or reads nothing; every run after that reads the last run's numbers, which is worse because it succeeds. One step doing both is SAFE001, not this.

### QC020 — PROC COMPARE narrowed by CRITERION, METHOD, ID or KEEP/DROP
**Severity:** High
**Detects:** `PROC COMPARE` narrowed by any of five things, in a fixed order, strictest first: `criterion=`, `method=absolute`, an `id` statement, `keep=`/`drop=` on either side, or neither `listall` nor `allobs`.
**Why it matters:** A validation compare is supposed to compare everything and accept nothing less than an exact match. Each of these takes part of that away — a tolerance accepts values that differ, an `id` pairs rows by key so a different order or a missing row can pass, `keep=`/`drop=` removes variables from the comparison, and without `listall` a failure names nothing that differed.

None is illegal and each has a legitimate use. What the finding says is that this comparison has not shown the two implementations agree; it has shown they agree about the part that was compared.

**One definition, in `evidence::unfair_because`.** This rule used to test three of the five and the report's QC card tested all five, so abc001's comparisons were "5 unfair" on one screen and "1 finding" on another — two true statements about one thing, with nothing to tell a reader there were two definitions. The reasons now live on `Comparison.unfair_because` and both read it.

**One severity, not two.** A criterion used to be High and everything else Medium, which put four of abc001's five comparisons a tier below the one they differ from only in which technique was used.

### SAFE011 — MERGE with no IN= to test which side a record came from
**Severity:** Low
**Detects:** A `MERGE` with `BY` where *no* contributor carries `IN=`.
**Why it matters:** A subject present in only one input still produces a row, with the other side's variables missing, and nothing in the step says whether that was intended.
**Why Info, and why not "fewer than all":** It used to fire whenever any contributor lacked `IN=`, which reported `merge a(in=x) b;` — the idiomatic form, where the flag goes on the side whose absence means something and the other side does not need one. That is most of the merges in any study. Whether an absent record matters is a question about the data that only the author can answer, so this is a note, not a defect.

## Formats

### FMT001 — Same format name defined twice with different values
**Severity:** Medium
**Detects:** One format name with more than one `PROC FORMAT` definition anywhere in the project.
**Evidence:** the name, and every definition site
**Why it matters:** Whichever definition runs last decides what a table says, so the output depends on run order rather than on the spec. Each file reads correctly on its own, which is what makes this hard to find by reading — only the pair is wrong. If the value lists differ, outputs built with each are labelled differently.

### FMT002 — Format used but never defined in this study
**Severity:** Info
**Detects:** A format applied in a `FORMAT` statement with no definition in the scanned code.
**Why it matters:** It comes from a site-wide catalog or an autoexec, which is normal. It is reported so the dependency is stated: whoever owns that catalog can change what this study's outputs say without touching this code.

## Logs

Only where Klew was given a log directory with `--logs`. Absent logs produce nothing at all — never "no errors found". A study that was not given logs has an unmeasured dimension, and Overview says so rather than showing a pass.

The scanner holds 21 patterns, taken from the list a working clinical
programmer keeps in their own log-checking macro. Each pattern has a phrase,
and the phrase is its identity: findings report **counts per pattern**, not one
total. "Eleven problems in this log" is a number nobody can act on; "2 × a
variable was read before it was set, 1 × a many-to-many merge" is a morning's
work with a place to start.

**Two bands, and the split is the domain expert's rather than SAS's.**
Seventeen of the twenty-one mean something is wrong and need fixing. Four are
worth a look and are rarely the whole story on their own. Which band a line
lands in is decided by what it means, never by what SAS called it — an
uninitialized variable is a `NOTE:` and it means a number is wrong; a missing
style sheet is a `WARNING:` and means nothing.

### LOG001 — ERROR, WARNING or bad NOTE in the log
**Severity:** Critical
**Detects:** `ERROR`, `WARNING`, `ATTN:`, and fourteen `NOTE:` patterns — a
variable read before it was set, a many-to-many merge, the same variable
defined two ways, a division by zero, invalid data or arguments, a type
conversion in either direction, missing values generated, a format that could
not be loaded, arithmetic that could not be performed, a value that did not fit
its `w.d` format, values that did not match, and a point plotted off the axis.
**Why it matters:** most of these are lines SAS calls notes. Each is how a
program produces a wrong answer while the run finishes green, which is worse
than a failure — a failure gets noticed. Every tool finds `ERROR`; these are
the reason a log is worth reading.
**Why High and not Critical:** the split asked for is two tiers. A third
invented here would rank one line above the rest for a reason nobody gave.

### LOG003 — NOTEs in the log worth reading
**Severity:** Info
**Detects:** four patterns, and only these four:

| Pattern | Why it is usually nothing |
|---|---|
| `will be overwritten by` | Usually a deliberate rebuild |
| `defaulted to a length of 200` | Untidy; a defect only if the value is truncated later |
| `has 0 observations` | A legitimately empty table is common, and the shell reporting it may be right |
| `duplicate key values were deleted` | What `nodupkey` is for |

**Why it is separate:** each is worth a look and none is evidence on its own.
Ranking them with the seventeen would train a reader to skim the whole family,
taking the ones that matter with it.

**LOG002 was removed.** It held the middle band, and there is no middle band —
a rule nothing can reach is dead weight, the same argument that removed the
four rules in D036. A test asserts no pattern maps to the empty band, because a
pattern quietly landing there would vanish from every report.

**Switching one off.** `[logs] ignore` in `klew.toml` takes a pattern named
either as the text appears in the log or as the phrase appears in the report.
An entry matching neither stops the run: a typo there would leave a team
believing they had switched a pattern off while it kept appearing, with nothing
saying the line did nothing. Suppression happens at the scan, so a hidden
pattern never reaches a count — a number that quietly includes lines the reader
was told are hidden is worse than no number.

**Two near-misses the tests hold.** `ERROR` and `WARNING` count only at the
start of a line, where SAS writes them: a title reading "Standard error of the
mean" is not a failed step. And `WARNING: Could not locate style reference` is
excluded by name — ODS writes it on every run in some setups, and one line that
always appears is one line a reader learns to scroll past. The habit does not
stop at that line.

## Run evidence

Everything else in Klew reads code. These read the files *around* the code —
the logs a run wrote and the listings it produced — and answer a question the
source cannot: can this study show that each of its programs actually ran, and
is anything here left over from one that no longer exists?

Only names and sizes are read. Nothing here opens a file except the log
scanner, which has its own section above.

**All of them stay silent where Klew was shown no log or output folder.** An
absent folder means the question was not asked. Reporting every program as
unrun on that basis would be the loudest possible way to say nothing, and it
is the failure mode this family has to avoid: these rules fire on *absence*,
and a rule that fires on absence is one bad guard away from firing on
everything.

### RUN001 — No .log for this program
**Severity:** High
**Detects:** A program with no `.log` of its own, matched on file stem.
**Not reported for:** programs in the setup folder (included by everything and
submitted by nothing, so their output appears inside somebody else's log),
macro libraries (every step inside a `%macro`, so submitting the file runs
nothing), and files with no steps at all.
**Why it matters:** Either it was never run, or it was run somewhere the logs
were not kept. From the outside those look the same, and both mean the study
cannot show what this program did.

Macro-library detection reads block structure rather than the entity's role,
because roles are attached when the report is assembled and a rule reading
`entity.role` always sees `None` — the mistake that made QC010 unable to fire
for two phases.

### RUN002 — PROC COMPARE with no .lst saved
**Severity:** High
**Detects:** A program running `PROC COMPARE` with no `.lst` of its own.
**Why it matters:** `PROC COMPARE` prints what differed to the listing. Without
one, the only record of what the comparison found is a return code nobody
kept, and the claim that QC passed rests on somebody remembering.
**Keyed on `PROC COMPARE`, not on a folder called `qc`,** because the procedure
means the same thing in every organisation and the folder name does not. A
rule keyed on convention fires on the studies that happen to share Klew's
guess and stays silent on the rest.

### RUN003 — .log with no matching program
**Severity:** Medium
**Detects:** A `.log` whose stem matches no program in the study.
**Why it matters:** Usually the program was renamed and its old evidence stayed
behind. That leaves a folder which looks complete and holds a log of code
nobody can read — and with `10_adam_adsl.log` and `10_adam_adsl_old.log` side
by side, the one a reviewer opens is whichever sorts first.
**Listings and outputs are excluded.** A log is named for the program that
wrote it, always — the one naming convention SAS itself enforces. Nothing else
is: a QC listing is named for its program, a table listing is named for the
table, and the two cannot be told apart from the file name. The rule's first
draft included `.lst` and fired on every table listing in the study;
`RUN003_nearmiss/output/t_14_3_1_ae.lst` is there so it cannot come back.

### RUN004 — Output file is 0 KB
**Severity:** Critical
**Detects:** Any log, listing or output of zero bytes.
**Why it matters:** That is the shape a step leaves when it dies before
writing: the file is present, so every check that the file exists passes, and
there is nothing in it to be right or wrong. An empty deliverable in an output
folder has almost certainly been sent to somebody.
**Zero bytes, deliberately, and nothing softer.** A one-line log is a real log.
A size threshold would report every short log on every study, and an empty file
cannot carry a comment explaining that it is meant to be empty.

### RUN006 — Output named in the code is not in the output folder
**Severity:** Critical
**Detects:** An output entity whose name matches no file in the output folder.
**Why it matters:** A program in this study writes it and it is not there.
Either the program did not run, or it ran and wrote somewhere else, and the
shell it belongs to is missing from what ships either way. This is the gap
nobody notices until a reviewer asks for the table by number.
**Matched on the stem, with the extension dropped.** The two sides disagree
about the extension more often than not: a program says
`%export_transfer(file=adsl)` and writes a `.csv`, the folder holds `adsl.xpt`
because the transfer spec asked for one, and both are talking about the same
deliverable. Treating that as a mismatch would report the one thing there that
is working — which is what `RUN006_nearmiss` holds.
**Silent on a deliverable whose name Klew could not read.** A name it could not
work out cannot be looked for. TRACE001 reports that, and claiming the file is
missing on top of it would assert something Klew does not know.

### RUN007 — File on disk that no program creates
**Kind:** Limitation
**Severity:** Info
**Detects:** An output file matching no deliverable any program in the study
writes.
**Why it is Info, and phrased as a question:** output folders legitimately hold
things no program here produced — the compiled CSR, a define.xml, a cover
letter, a figure drawn by hand. This rule cannot tell those from a table whose
program was deleted at the last amendment, and it says so rather than guessing.
**Where some deliverable names are unresolvable, it reports anyway and says how
many.** Going silent on the whole study was this rule's first draft. Nearly
every study routes at least one deliverable through a wrapper that builds the
name, so a blanket guard made the rule fire on almost nothing — and a rule that
is quiet because it gave up is worse than one that reports with its limits
attached, because only the second tells the reader which of the two it is
doing.

**Both rules assume the output's name can be read out of the code**, whether
directly or through a wrapper named in `klew.toml`. That assumption is common
and not universal: some organisations drive naming from a table of contents
held outside the code — a spreadsheet of shell number, title and target file
name, read by a wrapper at run time. There the program's name and its output's
name have no relationship, and the file name exists in no `.sas` file at all.

A study of that shape should switch both off until the mapping can be declared
(D039):

```toml
[rules]
disabled = ["RUN006", "RUN007"]
```

A rule whose assumption fails silently is worse than one switched off on
purpose.

## Design rules for all findings

0. **Every rule has a name a person can read.** `Rule::name()` and
   `Rule::looks_for()` are required methods with no default, so a rule cannot
   reach a report as an identifier. The ID is for filing a ticket; it is never
   a heading, a column, or a title on screen (D040).
1. **Deterministic text.** `detail` is generated from a template over structured `evidence`. Never free prose, never AI-generated. The same input always produces the same string.
2. **Always locatable.** Every finding has at least one `SourceSpan`.
3. **Acknowledge uncertainty.** Where a rule is heuristic (DEAD001, DEAD002, DEAD004), the text says so. Overclaiming destroys trust faster than missing a finding.
4. **No individual attribution.** Per D010 — findings describe code, never people.
5. **Suppressible, and the suppression has to work.** Every rule can be
   disabled or have its severity overridden in `klew.toml`, and
   `ignore_entities` is applied **centrally**, once, after a rule has run.

   It used to be each rule's job to ask, and nineteen of the forty-five never
   did — so `[rules.DOC001] ignore_entities = [...]` parsed, appeared in the
   report's own configuration snapshot, and did nothing. A study could carry
   a suppression list for years, see it echoed back in every report, and be
   reading findings it believed it had switched off.

   An entry that matches nothing is named in the report
   (`CheckSummary.unmatched_ignores`). A typo in a suppression list is the
   silent pass one config file further out.

6. **A check that could not look says so.** `Rule::cannot_check()` returns why a
   rule cannot be applied to this study — no driver to read an order from, no
   logs, no files from a run, no `PROC COMPARE`, no file dates. The report shows
   it as *not checked* with the reason, never as a pass.

   Thirteen rules had the bug this exists to prevent, and the shape was always
   the same: a guard that returns nothing, which the checklist prints as
   `pass`. On `clean_study` — the fixture whose entire purpose is to test that
   Klew stays quiet on good code — **13 of 45 checks were reporting a pass they
   had never earned**, including `LOG001`, which told a reader the logs were
   clean while the Run logs card on the same page said no logs had been given.

   The guards themselves were right. A study with no `logs/` folder is not a
   study whose programs all failed. What was wrong was calling the silence a
   result.
6. **No number nobody believes.** Cost estimation was removed in D019: `1.15 hours of technical debt for an entire codebase` is not credible, and one disbelieved number on a page takes the rest of the page with it. A rule may say a thing is expensive; it may not put an hour figure on it without calibration that does not yet exist.

## Configuration

```toml
[rules]
disabled = ["DOC003"]   # nothing is disabled by default

[rules.DUP001]
min_tokens = 50
severity_override = "high"

[rules.RISK001]
fan_in_threshold = 10
ignore_entities = ["WORK.ADSL"]
```

## Threshold calibration

Every threshold below was checked against `fixtures/projects/abc001_study`
(31 programs, 47 macros, 2,931 lines) on 2026-08-03. The rule is that a
threshold should sit at or above the 90th percentile of the population it
judges: a finding that fires on the median program is noise, not a finding.

| Threshold | Value | Population | p50 | p90 | max | crossing |
|---|---|---|---|---|---|---|
| `RISK002.complexity_threshold` | 20 | programs | 7 | 19 | 179 | 3 |
| `MAINT002.max_nesting_depth` | 5 | programs | 1 | 3 | 8 | 2 |
| `DOC003.min_loc` | 50 | programs | 59 | 177 | 586 | 19 |
| `DOC003.comment_ratio_threshold` | 0.05 | programs | 0.11 | 0.15 | 0.20 | 7 |
| `RISK001.fan_in_threshold` | 10 | macros | 2 | 5 | 12 | 1 |
| `MAINT001.max_params` | 10 | macros | 3 | 5 | 7 | 0 |
| `DUP001.max_copies` | 2 | clone groups | — | — | 3 | 1 |

None were changed. `MAINT001.max_params` is the one with no supporting
evidence — no macro in the fixture comes near 10 parameters, so the fixture
cannot say whether 10 is right. It is left alone rather than tuned to a
number the data does not support.

`DOC003.min_loc` is crossed by 19 of 31 programs, which looks high for a p90
rule. It is a *gate*, not a trigger: it only decides which programs are long
enough for the comment ratio to mean anything. The trigger is the comment
ratio, and three programs cross both.

The fixture is hand-written and 31 programs deep. It is the best evidence
available and not a substitute for a real corpus — these numbers should be
re-checked the first time Klew runs against real code.

## Adding a rule

1. Assign the next ID in its category — never reuse
2. Add an `Evidence` variant in `klew-model`
3. Implement `Rule` in `klew-findings`
4. Add a fixture that triggers it and one that nearly-but-doesn't
5. Document it here before merging
