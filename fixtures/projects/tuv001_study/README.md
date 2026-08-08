# TUV-001 — the realistic-study fixture

A Phase III, randomized (2:1), double-blind, placebo-controlled trial of TUV
200 mg oral monotherapy vs. placebo in previously-treated advanced NSCLC.
N=450 across ~60 sites in 12 countries. Primary endpoint PFS by BICR (RECIST
1.1); key secondary OS; ORR/DOR/DCR and safety as other secondaries.

**Every line here was written from scratch.** No client code, no real study
data, no real paths, no company names. Full derivation and provenance in
[`DESIGN.md`](DESIGN.md).

## Why it exists

`abc001_study` is built to exercise Klew's rules — every rule it covers fires,
every one has a near-miss, and that is the right shape for a rule-coverage
fixture. It is not built to answer a different question: does Klew hold up
against a study that looks like a real one, end to end — protocol through
submission package, real document types, a real eCTD shape, 21 SDTM domains
and 9 ADaM datasets built the way a real oncology trial builds them?

(An earlier fixture, `xyz001_study`, fired all 42 rules but was judged too
synthetic in its own construction to keep — "dummy and dirty" — and was
removed rather than kept as a compromise between the two goals.)

TUV-001 is that fixture. It is not tuned to fire every rule, and it is not
tuned to fire none. It is tuned to be plausible, and whatever Klew finds in
it is finds, not plants.

## Grounding

- **Document types**: protocol + Amendment 1, SAP v1.0 + v2.0, Investigator's
  Brochure, Data Management Plan, blank and filled CRF — all genuine
  multi-page PDFs (built via a markdown → puppeteer → PDF pipeline; no
  fixture document here is a `.md` file pretending to be a deliverable).
- **eCTD structure**: Module 1/5 layout and the `tabulations/sdtm` +
  `analysis/adam/{datasets,programs}` split are the CDISC Pilot Project's own
  public structure (still current — it is the FDA/ICH-defined shape). Its
  *content* is 2005–2013 vintage and was not modeled on; only the folder
  shape was reused.
- **Working-environment / package split**: `pgm/`, `docs/`, `data/`,
  `output/` vs. a separately-assembled `submission/` mirrors the PHUSE
  Statistical Computing Environment White Paper's own distinction between a
  study's working environment and its packaged deliverable.

## Shape

```
DESIGN.md         study identity, endpoints, domain/dataset/TFL list, build order
docs/
  protocol/  sap/  ib/  dmp/  crf/        8 real PDFs
pgm/
  config/    study_setup.sas, study_formats.sas
  macros/    m_assert_exists.sas, m_pct.sas — a small shared-macro library,
             not one macro per program the way the SDTM/ADaM layers are
  drivers/   run_sdtm.sas, run_adam.sas, run_tfl.sas, run_all.sas —
             QC is deliberately not called from any driver, see below
  sdtm/      21 domains — DM, SE, SV, EX, CM, AE, DS, MH, LB, VS, EG, SC,
             TU, TR, RS, TA, TE, TI, TV, TS, SUPPAE
  adam/      9 datasets — ADSL, ADAE, ADVS, ADLB, ADEG, ADCM, ADEX, ADTTE, ADRS
  tfl/       27 programs — ~26 ICH E3-numbered tables, listings and figures
  qc/{sdtm,adam,tfl}/   8 independent-programming QC programs, not double-run
             of the same code
  adhoc/     2 dated one-off requests, run once and never wired to a driver
  archive/   2 superseded programs, kept on disk rather than deleted —
             see "Documented quirks" below for why they matter
data/
  raw/  sdtm/  adam/  qc/   placeholder stubs only — see data/README.md
output/
  logs/      one .log per program that a driver actually runs
  tables/  listings/  figures/   the RTF deliverables the TFL layer writes
submission/          eCTD package, assembled last — see "Submission package" below
```

## Documented quirks

Several things surfaced while building this that are Klew behavior, or
deliberate real-world study structure, not authoring mistakes — each was
verified before being left in, and none should be "fixed" by editing the
fixture to make the finding disappear.

### `docs/SAS-PARSING.md` overclaims `KNOWN_PROCS`

`crates/klew-sas/src/extract.rs` `KNOWN_PROCS` does not include `LIFETEST`,
`MIXED`, or `LOGISTIC`, despite `docs/SAS-PARSING.md` listing them as known.
`PHREG` and `SGPLOT` are gaps neither the code nor the docs ever claimed.
TUV-001's efficacy programs use `PROC LIFETEST`, `PROC PHREG`, and
`PROC SGPLOT` (Kaplan–Meier, Cox PH, forest/waterfall plots — standard
oncology TTE analysis), so the audit reports 16 `UnknownConstruct`
diagnostics: `data=`/`out=` are read, everything else in those PROCs is not.
This is real doc/code disagreement, not a defect in this fixture — flagged,
not silently resolved, per `CLAUDE.md`'s rule to stop and ask when a doc and
the code disagree.

### `QC020` on 7 independent-QC comparisons

`PROC COMPARE` steps narrowed by `criterion=`, `method=`, an `ID` statement,
or `VAR`/`WITH` subsetting — every QC program in the study has at least one.
This is QC020 working as designed — `ID` and `VAR` narrowing are
deliberately treated as narrowing, per `docs/RULES-CATALOG.md` — not a
QC-authoring bug planted for the fixture. It grew from 4 to 7 instances when
Ext-Phase 2 added QC for `SDTM.AE`, `SDTM.EX` and `ADAM.ADAE`: every one of
those new comparisons uses the same real, ordinary `ID` idiom as the
originals, so the same real, ordinary finding fires on it.

### `SAFE002` + part of `DUP001` on the submission-package reference programs

`submission/m5/datasets/tuv001/analysis/adam/programs/` carries verbatim
copies of `adsl.sas`, `adtte.sas`, and `t-14-2-1-pfs.sas` — matching real
eCTD practice and the real CDISC pilot's own precedent of including a small
number of reference programs alongside the datasets they built. Because the
copies keep the same `%include`s and the same `libname adam`/output target
as the working-copy originals, Klew sees two programs writing
`ADAM.ADSL`, `ADAM.ADTTE`, and `T_14_2_1_PFS.RTF` — SAFE002 fires Critical,
and 3 of DUP001's 6 reported clone-pairs are these same copies (the other 3
are unrelated, pre-existing duplication elsewhere in the pgm/ tree).

This was investigated, not waved off. Klew's dataset identity
(`normalize_dataset`, `crates/klew-sas/src/symbols.rs:397`) keys purely on
the `LIB.MEMBER` text as written — the physical path resolved from a
`libname` statement (`AssignsLibref`, `crates/klew-sas/src/extract.rs:1509`)
is captured as a fact but never folds into that identity. An attempted fix
— overriding `libname adam` in the copies to point at a different physical
folder — was tried and confirmed **not** to change the finding: same 4
findings, same severities, only the code-identity hash changed. Renaming the
libref itself (e.g. `adam` → `asub`) would work, but was rejected: real
eCTD reference copies deliberately keep the *same* libref names as
production, so a reviewer can see at a glance it is the same code re-pointed
at a snapshot, not different code. Renaming it here would trade one
inaccuracy (a false positive) for another (an unrealistic program).

**Conclusion: this SAFE002/DUP001 signal is accepted as genuine and left in
place.** It is a real, if narrow, blind spot — Klew cannot currently tell
"the same program, copied for submission and never run" from "the same
dataset, actually built twice." Documented here rather than engineered away,
consistent with how every other quirk found while building this fixture
(the `LIFETEST`/`PHREG`/`SGPLOT` gap above, `QC020`'s `ID`/`VAR` behavior)
was handled.

### `RUN001` on the three submission-package reference programs

The same three copies from the SAFE002/DUP001 case above have no `.log` in
`output/logs/` — correctly. They are reference copies included in the
submission package to show FDA reviewers the exact code that built the
datasets; nothing in this study's own batch process ever executes them
standalone, so there is no log for them to have. A log appearing for these
would be the actual red flag — it would mean something ran a program that is
supposed to be a static, submitted artifact.

### `DEAD001` on `pgm/macros/m_pct.sas`

`m_pct` (the `n (pct%)` display-string macro) is in the shared library and
not yet called by anything — a genuine, ordinary state for a utility macro
library: added ahead of the table that will need it, not after. Left
visible rather than deleted or force-fed a call site just to silence the
finding; a later phase gives it one.

### `DEAD004` on the QC, adhoc and archive programs, and the submission-package reference copies

15 programs `pgm/drivers/run_all.sas` never reaches: the 8 independent QC
programs, the 2 `pgm/adhoc/` one-offs, the 2 `pgm/archive/` superseded
programs, and the 3 submission-package reference copies. All four groups
are correct exclusions, not gaps in the driver — QC runs on its own
schedule (the point of independent programming is that it does *not* share
a run path with what it is checking); an ad hoc pull is by definition a
one-time thing, run once by hand and never again; an archived program is,
by definition, not meant to run again at all; and the submission copies are
static artifacts by design, per the RUN001 entry above.

### `RISK001` on `ADAM.ADAE` and `SDTM.DM`

10 other places now depend on `ADAM.ADAE` — the safety TFL tables that
already read it, plus the two Ext-Phase 2 QC programs (`qc_adae.sas`,
`qc_t_14_3_1_ae_overall.sas`). A second `RISK001` fires on `SDTM.DM` for the
same reason, once `pgm/adhoc/2025_03_04_site31_dm_recheck.sas` became one
more reader of it. Both are genuine, not an artifact of adding QC or adhoc
code for its own sake: a widely-read dataset carrying a derivation mistake
produces wrong numbers everywhere it is read, and DM and ADAE are exactly
those datasets in this study — DM feeds every domain that needs ARM or
RFSTDTC, ADAE feeds every table in Section 14.3. `ADAM.ADAE`'s remedy text
("make it the best-tested thing in the study") reads as if nothing tests
it, which understates the `qc_adae.sas` that exists now; RISK001 measures
fan-in, not QC coverage, and the two are different questions with different
answers here.

### `FMT001` on the archived format catalog

`pgm/archive/v1_study_formats.sas` and the current
`pgm/config/study_formats.sas` both define `$RSF`, and they disagree: the
archived version has `"PR" = "Partial Reponse"` — a typo QC caught during
SAP v2.0 review, before any table was built against it, per the archived
file's own header. This is the one Ext-Phase 3 finding that was not
predicted going in; it fell straight out of grounding the archive in the
study's own real history (`adtte.sas`'s already-documented SAP v1.0 → v2.0
change) rather than inventing a reason to archive something. `DUP001` also
grows by one clone-pair here, for the same reason — the two catalogs are
identical except for that one label.

## Current baseline

80 programs read, 54 datasets in libraries, 84 in WORK. 10 things to fix (1
Critical, 3 High, 3 Medium, 3 Low) plus 16 notes (the `UnknownConstruct`
diagnostics above) — every one explained above, nothing else.
