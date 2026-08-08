# DEF002 — real-world syntax survivability

**Nothing here comes from a real study.** Written from scratch, neutral naming
throughout (`DEF-002`, compound `DEF`, `RAW`/`SDTM`/`ADAM` libraries). No
client code, no real data, no real paths, no company names.

## Why it exists, and why it is not another xyz001_study

`xyz001_study` already fires all 42 rules, each with a documented near-miss
beside it — that is the comprehensive fixture, and this one does not try to
repeat it. `abc001_study` exists to get metric thresholds calibrated against
realistic proportions — this one is not that either.

This fixture exists because of two real bugs found in the same afternoon by
running Klew against `phuse-org/phuse-scripts` — real, MIT-licensed, FDA-
contributed clinical SAS, just old (last touched 2016) — and neither existing
fixture has the patterns that found them:

- **A byte-offset bug that only shows up on CRLF files.** Every fixture in
  this corpus until now used bare `\n`. Real SAS almost never does — it comes
  out of Windows editors — and the bug it hid (`offset_of` in
  `klew-metrics::counts`) shipped past 600+ tests for exactly that reason.
- **A macro definition nested inside another statement.** `%macro`/`%mend`
  generating a `MERGE`/`SET` list from inside the statement itself. Structural
  parsing only recognised `%macro` at Base SAS statement start, so this was
  invisible entirely — worse, `%mend` then closed whatever step was open at
  the wrong place, orphaning everything after it. Fixed in `klew-sas::
  structure`; see `git log` for the commit, not this file — a fixture
  documents what it tests, not the fix's own history.

**Every `.sas` file here is CRLF, end to end**, verified byte-for-byte at
write time, not just claimed. That is the whole point: a fixture that talks
about CRLF but is not actually CRLF proves nothing.

## Shape

```
macros/    m_util.sas       three ordinary macros, one nothing calls
programs/
  01..03   SDTM              dm, ae, lb
  10..12   ADaM              adsl, adae, adlb
  20       one TLF table     demographics, via ods rtf direct (no wrapper
                              macro needed - D017 recognises it unprompted)
  90       run_all.sas       the driver, correctly ordered
expected/
  graph.json                 hand-traced, wired into klew-graph's golden
                              test suite (`def002_study_matches_its_golden_
                              graph`)
```

No `config/`, no `klew.toml`, no logs or output folders. Those are what
`abc001_study` and `xyz001_study` already exercise thoroughly; padding this
one out to match would just be size for its own sake, not more coverage of
what it actually tests.

## What is planted, and where

- **`03_sdtm_lb.sas`** — the mid-statement macro, twice: once building
  `SET`'s list, once building `MERGE`'s, proving the fix holds on a second,
  independent occurrence in the same file, not a one-off.
- **`10_adam_adsl.sas`** — the near-miss for the pattern above: an ordinary,
  top-level `%macro derive_trt`, proving the special-case handling in
  `open_macro_def` has not changed how the common case parses.
- **`11_adam_adae.sas`** — a `PROC SORT` followed by a redundant `run;
  quit;`, copied from a `PROC SQL` step and never trimmed, the way real code
  actually accumulates this. Must be reported as exactly what it is
  (`` `quit` with no open step ``) and must not lose anything after it — it
  does not, and `ADAM.ADAE` closes normally at the following `run;`. Also
  rebuilds itself (`data adam.adae; set adam.adae;`), which is deliberate:
  SAFE001 should fire, and does.
- **`macros/m_util.sas`**, called from `02_sdtm_ae.sas` — `PROC DATASETS
  MODIFY`, an unmodeled construct. Reported honestly (`PROC DATASETS
  \`modify\` names members Klew does not yet model`), not silently dropped,
  not mistaken for a step boundary.
- **`macros/m_util.sas`** — `%m_legacy_calc`, which nothing calls. DEAD001.

## A surprise worth keeping, not fixing

`%__panels;` — the *call*, not the definition — sits inside a `SET`/`MERGE`
list where a dataset name would go. Klew does not expand macros (D004), so it
cannot know that token is not one, and reports it as `WORK.__PANELS`: a real
entity in the graph, documented in `expected/graph.json`'s own comment. The
`%do` loop inside the macro body — the part that would actually generate
`RAW.LABS1`, `RAW.LABS2`, `RAW.LABS3` — never surfaces as dataset references
at all; it is walked for `%do`/`&i` bookkeeping, not rescanned as a step's own
statement list. Both are correct behaviour for a tool that does not expand
macros, not bugs — but a future reader who has not seen this fixture would
have no way to know that, so it is written down here.

## What is not here, deliberately

No circular macro pair (`xyz001_study` has one). No unresolvable runtime
dataset name via `call symput` (`xyz001_study` has one of those too). No QC
programs, no logs, no output folder. This fixture's job is the two bugs above
and their near-misses — reaching for full-study realism on top of that would
be duplicating fixtures that already do it better.
