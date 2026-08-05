# XYZ001 — the full-pipeline fixture

A 52-week randomised, double-blind, placebo-controlled Phase III study, written
from raw EDC extract through SDTM and ADaM to the tables, listings and figures
of a submission package. Three arms (Placebo / XYZ 10 mg / XYZ 20 mg), ~400
subjects, 24 sites, three countries, an interim cut and a final lock.

**Every line here was written from scratch.** No client code, no real study
data, no real paths, no company names. The CDISC pilot package was read for
house style — the `%let mypath` / `libname` opening, commented derivation
steps, `%macro stat1(varin=, ord=)` table shells — and nothing was copied from
it.

## Why it exists

`abc001_study` fires 22 of Klew's 42 rules. This one fires **all 42**, each
from a cause a clinical programmer would recognise, and every rule has a
legitimate lookalike beside it that must stay silent. `coverage.rs` asserts
both, so a rule that quietly stops working fails the suite instead of going
unnoticed.

It is also the standing performance fixture: **114 programs, 5,405 lines, 301
files**, audited in about half a second against a target of two.

## Shape

```
config/       00_setup  01_libnames  02_options  03_formats
macros/       17 shared macros
programs/
  sdtm/       16 domains, DM through trial design and supplemental qualifiers
  adam/       12 datasets, ADSL first and everything else merging from it
  tlf/        46 tables, listings and figures
  drivers/    run_all, run_sdtm, run_adam, run_tlf
qc/
  sdtm/       3 independent SDTM rebuilds
  adam/       4 independent ADaM rebuilds
  tlf/        2 double-programmed tables
  compare/    the .lst files those comparisons leave
transfer/     define.xml generation and the version 5 transport files
adhoc/        2 dated one-offs
archive/      2 superseded programs, still on disk
logs/         one .log per program, plus three from the 2023-11 rename
output/       the deliverables, define.xml, the transport files, and the
              things nothing here builds
data/         placeholders only; this repository holds no study data
documents/    protocol, SAP, shells, specs, DMP
klew.toml            layout, output wrapper, QC roles, thresholds, exclusions
klew-review.json     two findings closed and one in review, with reasons.
                     A report normally carries this itself; the file is kept
                     here to exercise the fallback for a team that would
                     rather keep it in version control
```

**A `.lst` is not a listing.** A `.lst` is what SAS's LISTING destination
writes. A *listing* is a deliverable — `l_16_2_06_ae`, one row per record for
the reviewer. They are different things and they live in different folders
here for that reason. Klew's own wording was corrected alongside this fixture
to say `.lst` wherever it means the file format: the viewer had been using the
one word for both, on two cards of the same report.

## What is planted, and where

Each of these is a thing that happens in real studies, written the way it
happens.

### Critical

| Rule | Where | What |
|---|---|---|
| GPP021 | `tlf/t_14_3_09_labshift.sas` | the shift table's log was 40 MB of cell notes, so it was sent to a file and never restored |
| HARD003 | `adam/54_adlb.sas`, `qc/adam/qc_adsl.sas` | a subject's ALT patched to unblock the interim DSUR; a re-entered subject's arm set by hand |
| LOG001 | 6 logs | a missing reference file, a repeated-BY merge, an uninitialised variable, an unresolved `%include`, an invalid numeric |
| RISK006 | `drivers/run_all.sas` | the ECG table was added "next to the other safety tables" — before the program that builds ADEG |
| RUN004 | `output/` | `define.xml` and one figure are zero bytes; the run failed after opening the file |
| RUN006 | 4 deliverables | named in code, absent from the output folder |
| SAFE002 | `adam/54_adlb.sas` + `adhoc/2024_02_14_relab_request.sas` | the ad-hoc rebuild after the lab reissued the chemistry panel still writes ADAM.ADLB |

### High

| Rule | Where | What |
|---|---|---|
| HARD001 | `transfer/90_define.sas`, `adhoc/…relab…` | a UNC path to the standards server, `C:\temp` in a one-off |
| QC010 | `qc/adam/qc_advs.sas` | 82% the same code as the program it checks |
| QC020 | `qc/adam/qc_adlb.sas` | `criterion=` + `method=relative` + `id` — it cannot fail |
| RUN001 | `sdtm/30_sc.sas`, `adam/64_adex.sas` | added after the batch list was last edited; run by hand and never added back |
| RUN002 | `qc/adam/qc_adlb.sas` and the two table QCs | compare, and their `.lst` was never kept |
| SAFE001 | 3 steps | including the LBSEQ pass that rebuilds SDTM.LB from itself |
| SAFE010 | `sdtm/20_cm.sas` | the dose-unit lookup "applies to every record, so it is joined without a key" |
| SAFE021 | `adam/64_adex.sas` | reads last run's dose pattern at the top, rebuilds it lower down |
| TRACE001 | `adam/68_adpc.sas` | the bioanalytical transfer name is looked up in the transfer log at run time |
| TRACE006 | `tlf/t_14_2_07_sens.sas` | the tipping-point macro was written for the FDA information request and never committed |

### Medium

DOC001 (3 headerless programs) · DUP001 (exact and renamed blocks) ·
FMT001 (`$TRTF` says "XYZ Low Dose" in the archive and "XYZ 10 mg" now) ·
GPP020 (`missing` and `orientation` disagree between files) ·
RISK001 (ADAE and ADQS, with SDTM.DM excluded in `klew.toml` and the ADAE row
closed in the review record) · RISK003 (`m_shared_lookup` and `m_shared_derive`
include each other) · RISK005 (an unclosed quote in the country table, an
unclosed comment in the Hy's Law table) · RUN003 (3 logs from the 2023-11
rename) · TRACE002 (the corporate define.xml generator, closed in the review
record) · TRACE003 (`%tipping_point`, `%define_xml`) ·
TRACE005 (`call execute` over a post-processing control table)

### Low and Info

DEAD001 (`m_legacy_v1.sas`, all five macros) · DEAD004 (unreached programs) ·
DOC002 · DOC003 · MAINT001 (`%make_table`, 14 parameters) ·
MAINT002 (the shift-table grading) · RISK002 (`m_tox_grade`) ·
SAFE011 (`t_14_3_15_labsumm.sas`, a merge with no `IN=` at all) ·
SAFE020 (`sdtm/18_vs.sas`, `proc sort;` with no `data=`) ·
EFF001 (`sdtm/26_eg.sas`) · FMT002 (`$CTCAEGR` from the corporate catalogue) ·
LOG003 · RUN007 · TRACE004

## The near-misses

These are the half that decides whether the tool is usable. Each is ordinary,
correct code that looks like a finding and must stay silent:

- `%assert_exists(data=, minobs=1)` — a parameter called `data`, not a DATA
  step. This one **found a real bug in Klew** on the fixture's first parse.
- `proc report data = &ds` — the DATA= option of a PROC, not a step.
- `%std_titles`, `%std_foot`, `%pct`, `%big_n` — called from everywhere, and
  none of them writes data.
- `%include "macros/m_shared_derive.sas"` resolves; the corporate UNC path does
  not, and they are different findings.
- `merge work.mh_coded (in = inmh) sdtm.dm (…)` — one `IN=` on the side whose
  absence means something, which is idiomatic and not SAFE011.
- ISO 8601 (`is8601da.`, `e8601dt.`) and `yymmddn8.` throughout — built in.
- `catx("-", STUDYID, SITEID, SUBJID)` — building USUBJID, not hardcoding one.
- `data _null_` writing `.csv` — output, not generated code.
- `qc/adam/qc_adae.sas` and the three SDTM rebuilds — written in SQL against
  the specification, deliberately not in the shape of the production DATA step.
  Independent QC, and it must not read as a copy.
- A large commented-out block and a comments-only header — not RISK005.

## What the fixture also documents about Klew

Three things show up here that no unit test would have surfaced:

1. **`&root` defeats output resolution.** Every real study builds paths from a
   root macro variable, so `ods rtf file = "&root/output/&out..rtf"` is
   unresolvable and RUN006/RUN007 see nothing — until `[[outputs.macros]]` in
   `klew.toml` names the wrapper. With it, deliverables go from 0 to 40 and
   RUN007 drops from 52 rows to 24. Without it the rules are technically
   correct and practically useless, which is worth knowing.

2. **The layout vocabulary has no `sdtm`/`adam`/`tlf`.** All three are
   `programs`, so the run-order phases come from data dependencies rather than
   from the folder. That works here because the dependencies are real.

3. **A dataset written only through a macro parameter has no visible
   lineage.** `%locf(…, out=adam.advs)` made ADVS look like an external input
   to the study that produced it. The programs here call the macro into a work
   dataset and write the permanent one themselves, which is both better
   practice and the only way the graph can see it.
