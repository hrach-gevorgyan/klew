# TUV-001 — the realistic-study fixture

A Phase III, randomized (2:1), double-blind, placebo-controlled trial of TUV
200 mg oral monotherapy vs. placebo in previously-treated advanced NSCLC.
N=450 across ~60 sites in 12 countries. Primary endpoint PFS by BICR (RECIST
1.1); key secondary OS; ORR/DOR/DCR and safety as other secondaries.

**Every line here was written from scratch.** No client code, no real study
data, no real paths, no company names. Full derivation and provenance in
[`DESIGN.md`](DESIGN.md).

## Why it exists

`abc001_study` is built to exercise Klew's rules — every rule it covers
fires, every one has a near-miss, and that is the right shape for a
rule-coverage fixture. TUV-001 started as an answer to a different
question: does Klew hold up against a study that looks like a real one,
end to end — protocol through submission package, real document types, a
real eCTD shape, 21 SDTM domains and 9 ADaM datasets built the way a real
oncology trial builds them? (An earlier fixture, `xyz001_study`, answered
the coverage question but was judged too synthetic in its own construction
to keep — "dummy and dirty" — and was removed rather than kept as a
compromise between the two goals.)

**That is still true, and it is not the whole story anymore.** Building the
infrastructure a realistic study actually needs — a batch driver, real
logs, broader QC, the adhoc requests and superseded programs every study
accumulates — turned out to close most of the coverage gap on its own, each
finding for a real, stated reason (see "Documented quirks" below). A final
pass (Ext-Phase 4) closed what was left with a small number of curated,
grounded cases: a rushed interim-analysis patch, an unreviewed lab-reissue
script, a handful of shared-library smells. **The result is every rule
fires, and every one still traces to a cause a clinical programmer would
recognise** — the property `xyz001_study` had, arrived at without building
a fixture that reads as a checklist.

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
klew.toml         declared layout + QC roles — see "Round 3" below
klew-review.json  reviewed findings, incl. one deliberately stale entry
docs/
  protocol/  sap/  ib/  dmp/  crf/  dsmb/  specs/  randomization/
             12 real PDFs, 2 real .xlsx mapping specs (see "Round 2" and
             "Round 3.5" below)
pgm/
  config/    study_setup.sas, study_formats.sas
  macros/    7 files, 8 macro definitions — a small library, not one macro
             per program the way the SDTM/ADaM layers are; 5 definitions
             are not called by anything yet, which is ordinary for a
             growing library and is explained below rather than papered
             over. The other 3 (m_assert_exists, and Round 3's
             m_std_open/m_std_close pair) are — the latter by every
             program in pgm/tfl/
  drivers/   run_sdtm.sas, run_adam.sas, run_tfl.sas, run_all.sas —
             QC is deliberately not called from any driver, see below
  sdtm/      23 domains — DM, SE, SV, EX, CM, AE, DS, MH, LB, VS, EG, SC,
             TU, TR, RS, TA, TE, TI, TV, TS, SUPPAE, SUPPDM, RELREC — the
             last two (Round 3.5) close the domain out: TU/TR's shared
             TULINID formalized as a relationship record, not just a
             variable name the two happen to agree on
  adam/      9 datasets — ADSL, ADAE, ADVS, ADLB, ADEG, ADCM, ADEX, ADTTE, ADRS
  tfl/       29 programs — ~26 ICH E3-numbered tables, listings and figures,
             one (Round 3.4) blocked on a macro that was never committed,
             and one (Round 3.5) a structured-facts pull for safety
             narratives — not narrative prose itself, see below
  qc/        11 independent-programming QC programs (qc/{sdtm,adam,tfl}/
             plus one generic dispatcher directly in qc/), not double-run
             of the same code — except one, on purpose, see below
  adhoc/     8 dated one-off requests, run once and never wired to a driver
  archive/   2 superseded programs, kept on disk rather than deleted —
             see "Documented quirks" below for why they matter
  transfer/  4 programs that build the submission's define.xml and .xpt
             files — the working end of what "Submission package" below
             only showed as finished output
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

### `QC020` on 8 independent-QC comparisons

`PROC COMPARE` steps narrowed by `criterion=`, `method=`, an `ID` statement,
or `VAR`/`WITH` subsetting — every QC program in the study has at least one.
This is QC020 working as designed — `ID` and `VAR` narrowing are
deliberately treated as narrowing, per `docs/RULES-CATALOG.md` — not a
QC-authoring bug planted for the fixture. It grew from 4 (the original
build) through 7 (Ext-Phase 2's `SDTM.AE`/`SDTM.EX`/`ADAM.ADAE` QC) to 8
(Ext-Phase 4's `qc_adcm.sas`): every new comparison uses the same real,
ordinary `ID` idiom as the originals, so the same real, ordinary finding
fires on it.

### `SAFE002` + part of `DUP001` on the submission-package reference programs

`submission/m5/datasets/tuv001/analysis/adam/programs/` carries verbatim
copies of `adsl.sas`, `adtte.sas`, and `t-14-2-1-pfs.sas` — matching real
eCTD practice and the real CDISC pilot's own precedent of including a small
number of reference programs alongside the datasets they built. Because the
copies keep the same `%include`s and the same `libname adam`/output target
as the working-copy originals, Klew sees two programs writing
`ADAM.ADSL`, `ADAM.ADTTE`, and `T_14_2_1_PFS.RTF` — SAFE002 fires Critical,
and 3 of DUP001's clone-pairs are these same copies (the rest are unrelated
duplication elsewhere in the tree, see the Ext-Phase 4 table below for the
newest of them). A fourth dataset, `SDTM.LB`, joins the SAFE002 count in
Ext-Phase 4 for an unrelated reason — see that section.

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

**Round 4 postscript.** Fixing `pgm/adam/adsl.sas`'s character-date bug
(see "Round 4" below) touched only the working copy, deliberately — the
submission-package copy is a frozen snapshot of what was actually
submitted, and a real eCTD sequence does not get quietly rewritten after
the fact when someone finds a bug in production weeks later. The two
copies now differ in more than the superficial way SAFE002 already
named: `submission/.../programs/adsl.sas` still computes `TRTSDT`/
`TRTEDT` the old, silently-character way. That is not an oversight left
over from this round — it is exactly the risk SAFE002 exists to name,
now demonstrated rather than theoretical: two programs building the same
dataset can drift apart in *behavior*, not just in text, and nothing
here would tell a reviewer which one is right without reading both.

### `RUN001` on the three submission-package reference programs

The same three copies from the SAFE002/DUP001 case above have no `.log` in
`output/logs/` — correctly. They are reference copies included in the
submission package to show FDA reviewers the exact code that built the
datasets; nothing in this study's own batch process ever executes them
standalone, so there is no log for them to have. A log appearing for these
would be the actual red flag — it would mean something ran a program that is
supposed to be a static, submitted artifact.

### `DEAD001` on 5 macros in `pgm/macros/`

`m_pct` was the first: in the shared library and not yet called by
anything — a genuine, ordinary state for a utility macro library, added
ahead of the table that will need it, not after. Ext-Phase 4 added four
more this is equally true of: `m_table_shell` (a table shell nothing has
been pointed at yet), `m_shared_lookup` and `m_shared_derive` (see
`RISK003` below — they call each other and nothing else calls either), and
`m_visit_window` (see `DOC002` below — undocumented *and* uncalled is two
separate findings about the same file, not one counted twice). None were
deleted or force-fed a call site just to silence the finding.

### `DEAD004` on the QC, adhoc and archive programs, the submission-package reference copies, 2 of the 4 `transfer/` programs, and one blocked TFL program

27 programs `pgm/drivers/run_all.sas` never reaches: the 11 independent QC
programs, the 8 `pgm/adhoc/` one-offs, the 2 `pgm/archive/` superseded
programs, the 3 submission-package reference copies,
`build_define_sdtm.sas`/`build_define_adam.sas`, and (Round 3.4)
`pgm/tfl/t_14_2_7_sens.sas`. All six groups are correct exclusions, not
gaps in the driver — QC runs on its own schedule (the point of independent
programming is that it does *not* share a run path with what it is
checking); an ad hoc pull is by definition a one-time thing, run once by
hand and never again; an archived program is, by definition, not meant to
run again at all; the submission copies are static artifacts by design,
per the RUN001 entry above; `transfer/` is a submission-assembly step run
at milestone points, not part of the daily `run_all.sas` batch (see
"Round 2"); and `t_14_2_7_sens.sas` cannot run until its missing macro
exists (see "Round 3.4").

`build_xpt_sdtm.sas` and `build_xpt_adam.sas` are conspicuously *not* on
this list, and that gap is real Klew behavior worth its own entry — see
"Round 2".

### `RISK001` on `ADAM.ADAE` and `SDTM.DM`

11 other places now depend on `ADAM.ADAE` — the safety TFL tables that
already read it, the Ext-Phase 2 QC programs (`qc_adae.sas`,
`qc_t_14_3_1_ae_overall.sas`), and (Round 3.5) `l_16_2_9_narrative_data.sas`.
A second `RISK001` fires on `SDTM.DM` — 14
other places, once `pgm/adhoc/2025_03_04_site31_dm_recheck.sas`, the
lab-reissue patch, and (Round 3.4) `2025_07_15_corp_standard_eval.sas`
each became one more reader of it. Both are genuine, not an artifact of
adding QC or adhoc code for its own sake: a widely-read dataset carrying a
derivation mistake produces
wrong numbers everywhere it is read, and DM and ADAE are exactly those
datasets in this study — DM feeds every domain that needs ARM or RFSTDTC,
ADAE feeds every table in Section 14.3. `ADAM.ADAE`'s remedy text ("make it
the best-tested thing in the study") reads as if nothing tests it, which
understates the `qc_adae.sas` that exists now; RISK001 measures fan-in, not
QC coverage, and the two are different questions with different answers
here.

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

## Ext-Phase 4 — curated issues, for full rule coverage

Everything above this section either fell out of building real
infrastructure or was investigated as a genuine Klew behavior. This section
is different and says so: after Ext-Phases 1–3, 10 of Klew's 42 rules had
still never fired on this study. Rather than invent 10 disconnected
one-line trigger files, each was folded into one of four small, coherent
real-world stories — the same discipline `xyz001_study` used, applied more
sparingly. Every row below is real code that does what it says; nothing
here is a trigger fixture wearing a filename.

### The stories

**`pgm/adhoc/2025_06_02_interim_dsmb_ae_patch.sas`** — a correction to one
subject's AE grade, confirmed by the medical monitor by email, needed
before the interim DSMB packet deadline (DESIGN.md §1: one planned interim
analysis). Written and run once, under time pressure, with no review before
the deadline.

**`pgm/adhoc/2025_02_10_lab_reissue_patch.sas`** — the central lab reissued
one subject's chemistry panel after a calibration error, two days before a
DSMB cut, with no time to route it through a spec amendment (the same real
pattern documented for `xyz001_study`'s own "relab" case). Patches `SDTM.LB`
in place rather than going back through `pgm/sdtm/lb.sas`.

**`pgm/qc/qc_by_control_table.sas`** — a generic QC entry point driven by a
control row instead of one program per domain, in the style CST's own
sample programs use. Which domain runs, and the per-site breakdown within
it, are both decided at run time from data — exactly the flexibility that
makes lineage unfollowable from the source, which two separate Traceability
rules exist to say plainly rather than guess at.

**`pgm/macros/m_shared_lookup.sas` + `m_shared_derive.sas`** — two small
shared utilities that grew together until each reached for a helper
already defined in the other. Nobody planned the cycle; that is exactly how
`RISK003` cases happen.

*(These four stories originally carried more than they do now — see
"Round 3.4" below for what moved out and why.)*

### Everything else, one row each

| Rule | Where | What |
|---|---|---|
| `HARD001` | `2025_06_02_interim_dsmb_ae_patch.sas` | `%let dsmbpath = C:\Users\jchen\...` — an unquoted local path |
| `HARD003` | `2025_06_02_interim_dsmb_ae_patch.sas`, `2025_02_10_lab_reissue_patch.sas` | `if usubjid = "TUV-001-0187-01"` / `"...0044-01"` — the interim patch and the lab correction, patched in place |
| `DOC001` | `2025_06_02_interim_dsmb_ae_patch.sas`, `2024_11_20_query_status_check.sas`, `2024_04_18_bulk_ae_recode.sas`, `m_visit_window.sas` | no header comment — see each file's own story below |
| `SAFE001` | `2025_02_10_lab_reissue_patch.sas` | `data sdtm.lb; set sdtm.lb;` |
| `SAFE010` | `2025_02_10_lab_reissue_patch.sas` | `merge sdtm.ex sdtm.dm;` with no `BY` |
| `SAFE020` | `2025_02_10_lab_reissue_patch.sas` | `proc sort; by usubjid;` — no `data=`, relies on `_LAST_` |
| `SAFE021` | `2025_02_10_lab_reissue_patch.sas` | previews `SDTM.LB` near the top, rewrites it further down |
| `EFF001` | `2025_02_10_lab_reissue_patch.sas` | `WORK.RECHECK` sorted twice by `usubjid`, nothing between |
| `TRACE001` | `qc_by_control_table.sas` | `data &outds; set &srcds;` — both names come from `call symputx`, nothing literal survives to anchor them |
| `TRACE005` | `qc_by_control_table.sas` | `call execute(...)` building a `PROC FREQ` per site |
| `RISK003` | `m_shared_lookup.sas` / `m_shared_derive.sas` | `%include` each other |
| `QC010` | `pgm/qc/adam/qc_adcm.sas` | 46% the same tokens as `pgm/adam/adcm.sas` (Round 4: was 52%, before `LABEL` statements shifted the ratio — see "Round 4") — started as a copy, the one real case of the thing `docs/RULES-CATALOG.md` describes as common and worth catching |
| `RISK006` | `pgm/drivers/run_adam.sas` | `adtte.sas` moved ahead of `adrs.sas` for the interim timeline; `adtte.sas`'s DOR parameter reads `ADAM.ADRS` |
| `RUN002` | 7 of the 8 `PROC COMPARE` QC programs (Round 3's `qc_ta.sas` among them) | only `qc_dm.sas` kept a `.lst` (`output/tables/qc_dm.lst`) |
| `RUN003` | `output/logs/adtte_interim_v0.log` | a log for a program older than the archived `v1_adtte_preamend1.sas` — orphaned by the same rename |
| `RUN004` | `output/tables/t_14_1_4_popn.rtf` | 0 bytes — the run that wrote it stopped partway through |
| `RUN006` | `pgm/tfl/l_16_2_7_2_deaths.sas` and (Round 3.4) `pgm/tfl/t_14_2_7_sens.sas` | writes a deliverable no file in `output/` matches — see "Round 3.4" for the second one |
| `RUN007` | `output/tables/t_14_2_7_sens_manual.rtf` | a tipping-point sensitivity table built by hand for an FDA information request — see "Round 3.4" for the program that was meant to replace it |
| `RISK005` | `pgm/adhoc/2024_11_20_query_status_check.sas` | `title "Sites Query Status - As Of Today's Cut;` — the closing quote is missing |
| `DOC002` | `pgm/macros/m_visit_window.sas` | no comment before or inside the macro |
| `DOC003` + `MAINT002` + `RISK002` | `pgm/adhoc/2024_04_18_bulk_ae_recode.sas` | 85 lines, 6-deep nested `IF`/`DO`, zero comments — a one-time bulk MedDRA verbatim-term cleanup, done once ahead of the coding vendor's next batch |
| `MAINT001` | `pgm/macros/m_table_shell.sas` | 11 parameters — a table shell grown one parameter at a time |
| `DUP001` (+1) | `2024_04_18_bulk_ae_recode.sas` | the recode's own branches repeat the same `if index(...) > 0 then do; ...; end;` shape often enough to clone-match each other |

`GPP021`, `GPP020`, `FMT002`, `TRACE002`, `TRACE003` and `TRACE006` moved
out of this phase's original files in Round 3.4 — see that section for
where they live now.

One rule already covered above grew for the same reason it did originally:
`SAFE002` also fires on `SDTM.LB` (the lab-reissue patch's self-rewrite is
*also* a second writer of it, alongside `pgm/sdtm/lb.sas` — one script, two
independent findings about it, both real).

## Round 2 — specs, transfer/, shells and charter

Three structural gaps, closed together after the 5-phase extension plan
above: real SDTM/ADaM mapping specifications (real studies build code
*against* a spec, and this one didn't have one); `pgm/transfer/`, the
programs that actually build the submission's `define.xml` and `.xpt`
files (Phase 7 had only ever placed the finished files, never the code
that makes them); and two companion documents — TLF shells and a DSMB
charter — that ground documents already implied elsewhere in the study
(`DESIGN.md` §1's "periodic safety review, one planned interim analysis";
Ext-Phase 4's DSMB-adjacent adhoc scripts).

**`docs/specs/tuv001_sdtm_spec_v1.0.xlsx` and `tuv001_adam_spec_v1.0.xlsx`**
— real, valid `.xlsx` workbooks, one domain-summary sheet plus fully
detailed variable-level sheets for the representative domains/datasets
(DM, AE, EX, LB, RS; ADSL, ADTTE) — the same "fully detailed for the ones
that matter, summary for the rest" scope discipline the define.xml files
already used in Phase 7, applied to a new document type rather than
invented fresh for it. Written to match the derivations already in
`pgm/sdtm/`/`pgm/adam/`, not the other way around — the code was the
source of truth, the spec documents what it already does.

**`pgm/transfer/`** — `build_define_sdtm.sas` and `build_define_adam.sas`
call a define.xml generator from the SAS Clinical Standards Toolkit
(`%cst_registerstandard`, `%definexml`) rather than building Define-XML by
hand — real practice; base SAS has no native Define-XML writer, and CST is
the one this session's own research (`sassoftware/clinical-standards-toolkit`,
archived but real) turned up. `build_xpt_sdtm.sas` and `build_xpt_adam.sas`
convert every permanent dataset to SAS Transport (XPORT v5) format, one
member per file per the submission convention — a `%macro` wrapping
`PROC COPY` + `LIBNAME ... XPORT`, called once per domain/dataset, not one
call per file.

**`docs/sap/tuv001_tlf_shells_v1.0.pdf`** — mock table/listing/figure
layouts for the SAP's TFL list, cross-referenced to `pgm/tfl/`'s file
names. **`docs/dsmb/tuv001_dsmb_charter_v1.0.pdf`** — membership, meeting
schedule, data flow and stopping rules for the DSMB `DESIGN.md` already
committed this study to; Section 4 explicitly distinguishes a scheduled
DSMB report from an ad hoc unblinded pull run outside the report cycle —
the exact distinction `2024_09_12_dsmb_safety_pull.sas` and
`2025_06_02_interim_dsmb_ae_patch.sas` already embody in code, now with
the document that says it's expected practice.

### Two things Round 2 found about Klew itself

**`PROC COPY` is not in `KNOWN_PROCS` either.** Same shape as the
`LIFETEST`/`PHREG`/`SGPLOT` gap above, found independently: `PROC COPY`
is a completely ordinary base-SAS procedure — arguably more common than
`LIFETEST`, since every submission's transport step uses it — and it is
not in `crates/klew-sas/src/extract.rs`'s `KNOWN_PROCS`, nor claimed by
`docs/SAS-PARSING.md`. 30 `UnknownConstruct` diagnostics (21 SDTM domains
+ 9 ADaM datasets): `data=`/`out=` are read from the `SELECT` statement's
target, nothing else in the step is. A second real, independently-found
gap, not a restatement of the first one.

**A macro that defines and immediately loops over itself reads as an
unused library, not a program that ran.** `build_xpt_sdtm.sas` defines
`%make_sdtm_xpt` and calls it 21 times at the top level — an extremely
ordinary real pattern, arguably more common than a macro *library* that
defines something and calls nothing. `RUN001`/`DEAD004` both use
`is_macro_library` (`crates/klew-findings/src/rules/run_evidence.rs:54`)
to exclude genuine libraries — "defines a macro, has zero top-level
`DATA`/`PROC` steps" — and that heuristic cannot tell "this file only
*defines* macros" from "this file defines one macro and immediately
*calls* it 21 times," because the calls themselves are not `DATA`/`PROC`
blocks. The result: `build_xpt_sdtm.sas`/`build_xpt_adam.sas` are silently
exempted from both "did this program leave a log" and "does any driver
reach this program," the same silence a truly passive, never-called macro
library earns correctly. This is a real, verified Klew limitation, not a
mistake in these two files — left as ordinary, realistic code rather than
restructured to dodge it, consistent with how the SAFE002/DUP001
libref-identity limitation above was handled: investigated, confirmed,
documented, not routed around.

## Round 3 — testing the product itself, not just the study

A full self-audit (prompted by asking: how realistic is this, really, and
what does it still not test?) turned up two different kinds of gap.
Rounds 1–2 mostly closed study-realism gaps. This round targets the other
kind: places where TUV-001 was realistic but still never exercised a real
Klew *feature*.

### `klew.toml` and `klew-review.json`

Neither existed before this round. Both did for the deleted
`xyz001_study`, and removing it took Klew's only fixture-level test of
declared layout, QC-role configuration, and the reviewed-finding workflow
with it — nothing since then had exercised any of the three.

`klew.toml` switches TUV to `mode = "declared"` (every current program
folder enumerated — confirmed same 94 programs, same code-identity hash
as auto-detection, so nothing fell outside the declared list) and adds
`[roles]` so `qc_by_control_table.sas` is recognised as QC by convention
rather than by running `PROC COMPARE` itself.

`klew-review.json` closes two findings and puts one in review, each with
a reason a real biostatistics lead would actually write — and, matching
`xyz001_study`'s own precedent exactly, keeps one entry **deliberately
stale**: it references `RISK001` on `SDTM.DM` at "10 other places," which
was true after Ext-Phase 2 and has not been true since Ext-Phase 3's site
recheck and Round 2's lab-reissue patch each became one more reader of
it. A run over this study now reports that stale entry as its own
diagnostic — "the reviewed finding ... no longer matches anything" —
exercising the one behavior a review file's whole design exists to
guarantee: a decision that stops matching comes back for a fresh one
rather than silently continuing to suppress something that changed
underneath it.

### Shared title/output macro, and a real Klew bug caught before it shipped

`pgm/macros/m_std_titles.sas` (`%m_std_open`/`%m_std_close`) replaces the
`ods rtf file="..." style=journal; title "...";` / `ods rtf close; title;`
block every one of the 27 `pgm/tfl/` programs used to repeat individually —
the shared-macro gap the Round 1 audit named first. `klew.toml` gained a
matching `[[outputs.macros]]` entry so Klew still reads a deliverable name
out of `%m_std_open(dest=...)`, the same way it already did for a direct
`ods rtf file=`.

The first version of this retrofit shipped a real bug, caught by reading
the generated code before running anything: `dest=output/tables/t_x.rtf`
(unquoted, at the macro call site) tokenizes as several separate tokens —
`output`, `/`, `tables`, ... — and Klew's output-macro scan reads only the
*first* token after `dest=`. Every retrofitted program's deliverable name
came back as literally `OUTPUT`, and `RUN006` on the missing deaths listing
started reporting the wrong program. Fixed by quoting the value at the call
site (`dest="output/tables/t_x.rtf"`, one token) and *removing* the quotes
inside the macro body (`ods rtf file=&dest`, not `file="&dest"`) — the
value already carries them. Reverted and rebuilt from a clean base rather
than patched over the broken version, the same discipline as everywhere
else uncommitted work in this repository turned out to need a second look.

Titles containing a comma or parentheses (most of them —
"Progression-Free Survival by BICR, Primary Definition (ITT Population)")
needed `title1=%str(...)` at the call site for the same reason: an
unprotected comma inside a macro call is an argument separator, not
punctuation.

One side effect worth naming rather than treating as noise: `DUP001`
dropped from 9 clone-pairs to 8. The boilerplate ODS-open block that used
to make one TFL program look like a near-duplicate of another is now
genuinely shared code, not two copies of the same four lines — the
retrofit fixed a real, if minor, duplication finding as a byproduct of
fixing the realism gap, not something planted separately.

A second harness gap surfaced during this work, the same shape as the
`--logs` gap Ext-Phase 4 found: `crates/klew-cli/tests/tuv001_baseline.rs`
built its `AuditOptions` with `reviews: Default::default()`, so it never
loaded `klew-review.json` at all — silently skipping the review-adjusted
counts and the stale-entry diagnostic for the two commits since Round 3.1
added that file. Fixed the same way as before: the harness now calls
`ReviewRecord::load(&root)` directly, mirroring `pipeline::run`'s own
no-`--review`-flag path, and the diagnostics test now expects the stale
review notice as one of the 53 `UnknownConstruct` diagnostics — it is one,
confirmed by running it rather than assumed.

### Near-misses

The other product gap the realism audit named: every curated issue from
Ext-Phase 4 on had a positive trigger written for it, and none had a
deliberate lookalike placed beside it to prove the rule stays quiet on
legitimate code — the discipline `xyz001_study` applied to *every* rule,
which this study had only applied by accident, where a near-miss happened
to already exist in ordinary code written for other reasons.

**Verified already present, not newly written:**

- `usubjid = catx("-", studyid, subjid)` — throughout every SDTM domain
  program. `HARD003` only fires on a subject *compared* in a condition;
  building the identifier is how every one of these programs starts, and
  none of them trip it.
- `%m_assert_exists(data=..., minobs=...)` in both `run_sdtm.sas` and
  `run_adam.sas` — a macro called correctly, right beside `TRACE003`'s
  three undefined-macro cases (`%corp_audit_trail`,
  `%cst_registerstandard`, `%definexml`), all real: the toolkit
  dependency exists, the study's own macro isn't one of them.
- `merge ... (in=insl ...) ...; by usubjid;` with a proper `BY` — every
  ADaM program. `SAFE010`'s one no-`BY` case
  (`2025_02_10_lab_reissue_patch.sas`) sits in a study where the correct
  form is the overwhelming majority, not the only example.
- `%include "pgm/config/study_setup.sas"` — every program in the study.
  `TRACE006`'s one missing include (`m_domain_qc_ae.sas`) is the
  exception in a codebase where every other `%include` resolves.
- `$SEXF`/`$TRTF`/`$ECOGF`/`$CTCAEGRF` — all four defined identically in
  both `pgm/config/study_formats.sas` and the archived
  `pgm/archive/v1_study_formats.sas`. `FMT001` hashes each definition's
  *content*, not just whether a name appears twice
  (`crates/klew-findings/src/rules/formats.rs`), so these four sit right
  beside `$RSF` — the one that actually differs — and correctly stay
  silent.
- Most of `run_sdtm.sas`/`run_adam.sas`/`run_tfl.sas` — correctly
  ordered. `RISK006`'s one violation (`adtte.sas` before `adrs.sas`) is
  a single deliberate mistake in an otherwise-correct dependency order,
  not the driver's general state.

**Written this round, because no natural example existed:**

- `pgm/qc/sdtm/qc_ta.sas` — a full, unqualified `PROC COMPARE` (no
  `criterion=`, no `id`, no `keep=`/`drop=`, `listall`). Every other QC
  program in the study narrows its comparison somehow, which is exactly
  what made all 8 of them `QC020` cases; nothing demonstrated that Klew
  recognises a comparison done the strict way. Transcribed from the
  protocol table via `datalines` rather than reproducing `ta.sas`'s own
  `DO`-loop — the first version copied that loop and, correctly, tripped
  `QC010` as well, which defeated the point of an isolated `QC020`
  near-miss. Two independent transcriptions of a fixed design should
  agree on the six rows, not on how the code producing them is written.
- `pgm/adhoc/2025_05_03_bulk_freq_check.sas` — two near-misses in one
  real scenario. `proc printto log="..." new; ... proc printto; run;`
  around one noisy cross-tab is `GPP021`'s clean counterpart to
  `2025_06_02_interim_dsmb_ae_patch.sas`'s `options nonotes;` left
  permanently on. And `data work.ae_wide; set work.ae_wide; aetermf =
  upcase(aeterm); run;` — adding a derived variable to a WORK dataset in
  place — is `SAFE001`'s ordinary WORK-level form, beside
  `2025_02_10_lab_reissue_patch.sas`'s one *permanent*-dataset case
  (`data sdtm.lb; set sdtm.lb;`), which is what actually destroys
  something.

### Round 3.4 — rebalancing two over-dense files

The realism audit's most concrete self-criticism: two Ext-Phase 4 files
carried more distinct problem categories than one real script plausibly
would, reading as constructed-to-hit-rules on a second look rather than as
ordinary bad luck. Fixed by splitting each into two smaller, separately
motivated files rather than deleting anything.

**`2025_06_02_interim_dsmb_ae_patch.sas`** kept only what one rushed,
unreviewed subject-level patch plausibly has wrong with it: `DOC001`
(no header), `HARD001` (the unquoted local path), `HARD003` (the
hardcoded subject). `GPP021`, `GPP020`, `FMT002`, `TRACE002` and
`TRACE003` moved to a new file with its own real reason to exist —
**`2025_07_15_corp_standard_eval.sas`**, a one-off trial of a corporate
standard header macro and region-code catalog ahead of a decision on
adopting them for the next protocol amendment. `options nonotes;` and the
undefined format both belong to *that* evaluation, not to the AE patch —
a cleaner story on both sides of the split, not just a shorter one.

**`qc_by_control_table.sas`** kept `TRACE001` (the control-table-driven
dataset name) and `TRACE005` (the `call execute` per-site loop) — one
coherent "generic dispatcher" story. `TRACE006` (the missing `%include`)
moved to a new, real program: **`pgm/tfl/t_14_2_7_sens.sas`**, the
tipping-point sensitivity table someone started writing to *replace*
`output/tables/t_14_2_7_sens_manual.rtf` — the hand-built stopgap `RUN007`
already documented — after the FDA information request, blocked on
`m_tipping_point.sas` never actually being committed. This is a strictly
better story than the two rules sitting in unrelated files: the hand-built
table now has an explicit reason to exist (the real program that was
supposed to replace it can't run), and the failure cascades exactly the
way a missing include really would — the file also can't call
`%m_tipping_point` once it's undefined (a new `TRACE003` instance) and
never produces its claimed `t_14_2_7_sens.rtf` (a new `RUN006` instance,
alongside the deaths listing). Not wired into `run_tfl.sas`, correctly,
since it cannot run.

Both splits were re-verified with a full findings diff, the same
discipline as every other change to this fixture: every relocated rule
still fires from its new location, nothing silently stopped working, and
each new consequence (the two `RUN006`/`TRACE003` additions, `SDTM.DM`'s
`RISK001` fan-in moving from 13 to 14 once `2025_07_15_corp_standard_eval.sas`
became one more reader of it) is a real, traceable effect of the code
change rather than noise. One piece of fixture bookkeeping needed fixing
alongside the code: `klew-review.json`'s closed `TRACE002` entry was keyed
to the old file path and stopped matching the moment the code moved — a
real maintenance task, re-keyed to the new location rather than left
stale, since only the *other* entry in that file is deliberately left
that way.

### Round 3.5 — RELREC, SUPPDM, and two documents

The last realism gaps the audit named. Two were domain-model gaps that
only showed up once the Relationship class was looked at directly, not
just "does every class have at least one domain": the study had SUPPAE
and nothing else, and TU/TR's shared `TULINID` was a link nothing in the
data actually formalized — two lesion-tracking programs agreeing on a
variable name is not the same as a relationship record. `sdtm/relrec.sas`
builds it: one row per tumor lesion, `RDOMAIN` = TU and TR, linked by
`IDVAR`/`IDVARVAL`/`RELID`. `sdtm/suppdm.sas` adds the one DM qualifier
(`RACEOTH`, the free-text race field CDISC keeps as a supplemental
variable rather than a DM column) the study had always collected on the
demography CRF page but never modeled. Both wired into
`pgm/drivers/run_sdtm.sas`, both copied to `.xpt` by
`pgm/transfer/build_xpt_sdtm.sas` alongside the other 21 domains (21 → 23
`%make_sdtm_xpt` calls, the log and header comment updated to match), and
both given a dataset-level `ItemGroupDef` in the submission `define.xml`,
the same minimal entry SUPPAE already had.

The other two were documentation gaps the "12 real PDFs" line had been
carrying since Ext-Phase 5 without anyone checking whether a randomized,
DSMB-monitored trial can actually be audited without them:
`docs/randomization/tuv001_randomization_plan_v1.0.pdf` (block size,
IWRS integration, blinding and the unblinding SOP DESIGN.md's 2:1
stratified design has described since Phase 1 but never had its own
source document) and `docs/specs/tuv001_controlled_terminology_v1.0.pdf`
(the CDISC CT, MedDRA, CTCAE v5.0, WHODrug and ISO 8601 version pins
every SDTM/ADaM program in this study assumes but, until now, never
recorded anywhere a reviewer could check them against).

`pgm/tfl/l_16_2_9_narrative_data.sas` closes the last one: a structured
listing — `USUBJID`, AE term, dates, outcome, disposition, pulled from
`adam.adae` and `adam.adsl` — feeding the one worked safety narrative in
`submission/.../narratives.txt`. Deliberately **not** a narrative-prose
generator; the point being demonstrated is traceability from the prose a
person writes back to the data it was written from, not that Klew's
fixture should pretend to write case narratives itself. `narratives.txt`
now says so directly, naming the listing as its structured-fact source.
Wired into `run_tfl.sas`, so — unlike `t_14_2_7_sens.sas` next to it in
Round 3.4 — it does *not* add to `DEAD004`'s 27 unreached programs.

Adding `l_16_2_9_narrative_data.sas` as an 11th reader of `adam.adae`
moved `RISK001`'s fan-in finding on that dataset from "10 other places"
to "11" — the same shape as Round 3.4's `TRACE002` re-key, and caught the
same way, by checking the CLI's own "N finding(s) closed" line after the
re-run rather than assuming the count held. `klew-review.json`'s closed
entry for that finding was re-keyed to match; the *other* closed
`RISK001` entry, on `SDTM.DM`, stays deliberately stale, per Round 3.1.

## Round 4 — checked against CDISC and FDA, not just against Klew

Every prior round asked whether Klew found what it should on this study.
This round asked the opposite question: is the study itself *right*, by
the standards Klew doesn't check — CDISC SDTM/ADaM conformance, FDA
Technical Conformance Guide expectations, and plain clinical-programming
logic? Three independent reviews (SDTM domains, ADaM datasets, submission
package), each explicitly told to ignore anything already on the
documented-quirks list, found real, non-overlapping defects. None of them
are things Klew's own rules look for — Klew analyzes code structure, not
whether `AETOXGR` is the right SAS type — which is exactly why they had
survived three earlier rounds of Klew-driven polishing.

### SDTM: two silent-corruption bugs, and structural gaps in six domains

**`RSEVAL`/`TREVAL` truncated to 12 characters.** `rs.sas` and `tr.sas`
each stack two `DATA` steps — one assigning `"INVESTIGATOR"` (12 chars),
one assigning `"INDEPENDENT ASSESSOR"` (21 chars) — with no `LENGTH`
statement. SAS fixes a variable's length from the *first* input dataset
it sees, so every BICR record silently truncated to `"INDEPENDENT "`
once the two were stacked. Every downstream `where rseval =
"INDEPENDENT ASSESSOR"` — the primary PFS-by-BICR endpoint, ORR, DOR, the
waterfall plot — would have matched zero rows. A real QC programmer
finds this on the first cross-tab; nothing about it looks like a coding
mistake until someone runs a `PROC FREQ` on the evaluator variable. Fixed
by giving both intermediate steps an explicit `LENGTH rseval $30;` /
`LENGTH treval $30;` before the assignment.

**`AETOXGR` built numeric; `define.xml` (correctly) declares it
character.** CDISC requires all `--TOXGR` variables to be Character;
`ae.sas` built it from `ctcaegr`, which is numeric, with no conversion.
Fixed with `put(ctcaegr, 1.)` and an explicit `LENGTH`.

**`DM.SUBJID` was renamed to `SITEID`.** `dm.sas` did
`rename subjid = siteid;` — dropping the SDTMIG-required `SUBJID`
entirely and putting subject numbers into what should be a site code.
`ae.sas`/`ex.sas` then joined back to `DM` on `siteid` as if it were
`subjid` — it "worked" only because the mislabeled value happened to be
right. `pgm/adhoc/2025_03_04_site31_dm_recheck.sas` already expected a
*real* `SITEID` from `RAW.DEMOG` (`where=(siteid = "SITE31")`) — the
correct source was sitting right there and `dm.sas` just never read it.
Fixed by pulling `SITEID` straight from `RAW.DEMOG` and leaving `SUBJID`
alone; `ae.sas`/`ex.sas`/`qc_ae.sas`'s joins switched back to `subjid`;
`qc_by_control_table.sas`'s `by siteid` (TRACE005's per-site loop) needed
an explicit `PROC SORT` first, since it had only ever been correct by
coincidence of `siteid` holding already-subjid-ordered values.

**`DM` shipped a raw birth date into the submitted dataset.** `BRTHDAT`
was kept only long enough to derive `AGE`, then carried into `sdtm.dm`
anyway and copied straight into `dm.xpt` by `build_xpt_sdtm.sas` — a
column not in `define.xml`, and a real PHI leak into a document meant to
travel to FDA. SDTM reduces date of birth to `AGE`/`AGEU` by design.
Fixed by dropping it from `sdtm.dm`'s final `keep=`.

**`DM` was missing `ARMCD`/`ACTARMCD` and `RFENDTC`**, all Required for a
randomized trial — `TA` had coded arms (`"TUV"`/`"PLACEBO"`) that nothing
in `DM` ever used. Fixed by deriving `ARMCD`/`ACTARMCD` from `TRTARM`,
and `RFENDTC` from the disposition date.

**Six domains were missing their own `--SEQ`**: `EX`, `CM`, `SV`, `SC`
(absent), `SE` (used a bare `seq` instead of `SESEQ`), `TS` (absent).
Every other domain built one correctly; these six just hadn't. Fixed by
adding the counter to each, matching the pattern already used elsewhere
in the study.

**`SUPPAE.IDVARVAL` pointed at the wrong `AESEQ`.** It was set from
`raw.ae`'s own row position within the hospitalization-only subset, not
from `AESEQ` as `ae.sas` actually assigns it (a running counter over the
*full* file). Fixed by numbering the full file identically to `ae.sas`
before filtering to hospitalization rows, so `IDVARVAL` names the AE
record it actually qualifies.

**`RELREC.RELID`** was `$10` — shorter than `USUBJID` alone (`TUV-001-
####-##`, ~15 chars), so every subject collapsed to the same first-10-
characters value, defeating the one thing `RELID` exists to do. Widened
to `$40`.

**`EX` was missing `EXENDTC`**, and **`DS` was missing `DSTERM`** (the
verbatim disposition term — only the standardized `DSDECOD` existed).
Both added. **`TS`** gained `SEXPOP`/`AGEMIN`/`STOPRULE`/`RANDQT` —
completeness parameters a Phase III randomized trial's `TS` is expected
to carry and this one didn't.

### ADaM: a character-date bug that would have corrupted most of the layer

**`ADSL.TRTSDT`/`TRTEDT` were built character, not numeric.** `adsl.sas`
took `min`/`max` of `EXSTDTC` (a character ISO 8601 string) in `PROC
SQL` and slapped a numeric `is8601da.` format on the result — every
downstream numeric comparison against them (`ADVS`/`ADLB`/`ADEG`'s
`where adt <= trtsdt`, `ADEX`'s `trtedt - trtsdt + 1`) was comparing or
subtracting against a character value. Fixed by wrapping both in
`input(exstdtc, is8601da.)`, the same pattern `adtte.sas` already used
correctly for `PROGDT` two lines away — the bug was a program that
missed its own neighbor's convention, not an unknown one.

**`ADRS` was never built as BDS** — no `PARAMCD`/`PARAM`/`AVAL`,
despite `DESIGN.md` committing it to the standard ADaM shape every other
analysis dataset uses. Restructured to `PARAMCD`="BESTRESP", one row per
subject (a single best-overall-response summary is still valid BDS — it
is just not a repeating parameter the way PFS/OS are), with `AVALC`
carrying the response category and a new `RSPDT` carrying the date it
was confirmed.

**`ADTTE`'s `DOR` measured duration from randomization, not from
response.** A responder's duration-of-response clock starts when the
response was confirmed, not at study entry; the original derivation
computed `adt - randdt` for every parameter, DOR included. Fixed to read
`ADRS`'s new `RSPDT` and compute `adt - rspdt`. **`PFS-INV`** — the
investigator-assessed secondary PFS `DESIGN.md` names alongside BICR —
was simply absent from `PARAMCD`; added, built identically to the
primary BICR definition but from `RSEVAL`/`TREVAL`="INVESTIGATOR"
records (which only became usable once the truncation bug above was
fixed).

### Submission package: dangling references and undocumented additions

Both `define.xml` files declared a `def:ArchiveLocationID` on every
`ItemGroupDef` with no `<def:leaf>` anywhere to resolve it — a dangling
reference that fails Define-XML/Pinnacle 21 validation, on every domain
including the three fully-detailed ones. Added a `<def:leaf>` per
dataset, matching the actual `.xpt` filenames already in `submission/`,
plus a `def:CommentDef` for `RELREC`'s derivation. `csdrg.pdf`/
`adrg.pdf` never mentioned `RELREC`/`SUPPDM` (both added in Round 3.5)
or `PFS-INV`/`ADRS`'s BDS structure (both added this round) — regenerated
from their markdown sources with both gaps closed, through the same
markdown-to-PDF pipeline Round 3.5's new documents used.
`narratives.txt` sat in Module 5 as a raw `.txt` file, which real eCTD
Module 5 content is not; converted to `narratives.pdf`, same pipeline.

### `LABEL` statements: zero of them, anywhere

Every `.sas` program building an SDTM or ADaM dataset had zero `LABEL`
statements — every submitted variable would carry a blank label, despite
both `define.xml` files giving each declared `ItemDef` a description
that had nothing to attach to. Added standard CDISC-conventional labels
(`≤40` characters) to every variable in all 23 SDTM domains and all 9
ADaM datasets. Variables that arrive by a straight `MERGE`/`SET` from an
already-labeled source (e.g. `ADAE` reading most of its columns straight
off `SDTM.AE`) keep that source's label automatically — SAS carries a
variable's label across a simple `set`/`merge` — so only genuinely new,
program-computed variables needed a label of their own.

### Side effects, verified rather than assumed

Two things moved as a direct, traceable consequence of the above, not as
drift:

- **`DUP001` grew from 8 to 10 duplicated blocks — entirely from
  `PFS-INV`, not from the `LABEL` statements.** Verified by re-running
  the audit against the pre-Round-4 commit and diffing the two instance
  lists directly, not assumed: 7 of the original 8 clone-pairs are the
  same pairing before and after this round (six at the identical line,
  one — `adsl.sas`'s clone against its frozen submission-package copy —
  at a shifted line, since editing one side of that pair narrowed the
  matching span rather than moving it). Only `adtte.sas` changed — its
  pre-Round-4 span already covered the file almost end to end
  (`PFS`/`PFSCENS`/`OS`/`DOR` were already near-identical
  progression/censoring blocks, one of the original 8), and adding
  `PFS-INV` as a fifth, structurally-identical block split that one span
  into three reported instances: 8 pairs plus 2 = 10. A realistic
  pattern in its own right — a time-to-event parameter added after the
  others tends to get copied from its nearest sibling rather than
  refactored into a shared macro. The `LABEL` statements never entered
  into it: an earlier draft of this section claimed they did, without
  checking against the pre/post finding data; corrected here.
- **`QC010` moved from High to Medium.** `pgm/qc/adam/qc_adcm.sas`'s
  similarity to `pgm/adam/adcm.sas` dropped from 52% to 46% once `LABEL`
  statements changed the token count on the production side, crossing
  the rule's own 50% High/Medium threshold
  (`crates/klew-findings/src/rules/safeguards.rs`) — not a rule change,
  a ratio genuinely moving. This also stopped `klew-review.json`'s
  in-review entry for it from matching (its key names the old 52%);
  re-keyed to 46%, the same maintenance shape as every prior round's
  re-keys.

Every claim above was checked against a real `klew audit` re-run, not
assumed: all 42 rules still fire, 0 checks skipped, and the
`UnknownConstruct`/`UnterminatedString` diagnostic counts came back
identical to the pre-Round-4 baseline — confirming nothing in this round
introduced a new unresolvable reference, only fixed existing ones.

## Round 5 — a real bug in Klew, found by reading its own report

Every prior round asked whether this study's *findings* were right. This
round asked whether the *report* was — read cover to cover, a-z, the way a
study lead actually would, not just spot-checked. It found a genuine defect
in Klew itself, not in the study: `program_run_order()` and
`lineage_forward()` (`crates/klew-graph/src/lib.rs`) deduplicate WORK
datasets by name alone, the same way every other dataset is deduplicated —
correct for `SDTM.DM`, wrong for `WORK.EXSUM`, which is scratch space local
to whichever program built it. Two programs that each build their own,
unrelated `work.exsum` looked, to the graph, like one program handing data
to the other. On this study that phantom hand-off cascaded: the two
programs it started with pulled in everything downstream of either of them,
and **"What runs, and when" reported 55 of 102 programs — over half the
study — as "order could not be worked out."** The Traceability tab's "if
this changes, what has to run again" had the same root cause: asking what
depends on `ADAM.ADSL` answered, among 55 programs, `pgm/adam/adsl.sas`
itself.

**The fix, in `klew-graph`:** a WORK name only means the same thing to two
programs that could actually share a session — reachable from the same
driver, by `%include`, transitively. A new `reachable_from_drivers()`
answers that (`None` when the study has no driver at all, the same honesty
`DEAD004` already insists on rather than calling every program unreached).
`program_run_order()` now skips a WORK-targeted edge from a program that
isn't reachable; a permanent dataset gets no such exception, since
`SDTM.DM` really is the same dataset everywhere, reachable or not. Two new
tests lock in both halves: an archived predecessor sharing a WORK name with
the program that replaced it must not manufacture a cycle, and two programs
a driver actually runs sharing a genuine WORK hand-off still must.

**What the fix uncovered, once the false cycle stopped hiding it:** ten
*real* coincidences — independently-written programs each choosing an
obvious, generic scratch name (`work.baseline`, `work.pfs`, `work.pt_n`) for
an unrelated computation, all `%include`d into one session by
`run_all.sas`. Harmless today, and exactly the kind of accident a reordered
`%include` turns into a silently wrong number tomorrow — the risk
`program_run_order()` exists to name. Fixed in the fixture, not papered
over: `pgm/adam/adex.sas`'s `work.exsum` (the original collision, present
since the very first commit of this study, `git show aa4e951`), then
`work.baseline` across `adeg.sas`/`adlb.sas`/`advs.sas`, `work.rs_bicr`
between `adrs.sas` and `sdtm/rs.sas`, and `work.pfs`/`work.os`/`work.dor`/
`work.logrank`/`work.hr`/`work.deaths`/`work.subj_pt`/`work.pt_n` across
nine `pgm/tfl/` programs — each given its own name rather than the one
every neighbor also reached for. Verified after every rename: same 46
findings, same severities, `DUP001` unchanged at 10 (none of these blocks
were the duplication it already knew about). "Order could not be worked
out" went from 55 to 0; "Then, produce the tables, listings and figures"
— empty before, since every one of the 30 `Output`-role programs was
caught in the phantom cycle — now shows all 30.

**Two more real defects, same underlying pattern**, found by checking
whether an Inventory-style summary agreed with the rule it was
summarizing, rather than assuming it did:

- The Formats table (`viewFormats`, `viewer/app.js`) warned "whichever
  loads last is the one a table uses" for *every* format defined more than
  once — including four format catalogs defined identically in two files
  on purpose (Round 3's `FMT001` near-miss). `FMT001` itself already hashes
  each definition's content and stays quiet on those four; the table just
  never asked it. Fixed to read `FMT001`'s own verdict per format instead
  of recomputing a cruder one from a bare count.
- The Programs table's "no log" column marked 12 programs alike — the 3
  `RUN001` actually flags (the submission-copy reference programs) and 9
  more (setup files, macro libraries) `RUN001`'s own detail text already
  says are expected to have none. Fixed to read which programs `RUN001`
  named and say "no log expected" for the rest, instead of one undifferentiated
  warning.

Both share the exact shape of a bug this project has fixed before, in the
QC-coverage card's `unfairness()` (see "Round 3" above): a summary view
recomputing its own judgment instead of reading the one the responsible
rule already reached, so the two can silently disagree. Neither
`viewFormats` nor `viewPrograms` gained new logic to decide anything — both
now just ask the finding.

## Current baseline

102 programs read, 58 datasets in libraries, 124 in WORK. 46 findings total
(7 Critical, 9 High, 16 Medium, 9 Low, 5 Info — Problems and Limitations
together, unaffected by review status) — 38 Problems left to fix once
`klew-review.json`'s 2 closed findings are set aside, 1 more in review —
plus 6 things Klew could not follow (1 High, 2 Medium, 3 Info) plus 56
notes (55 `UnknownConstruct` — 16 the `LIFETEST`/`PHREG`/`SGPLOT` gap, 32
the `PROC COPY` gap (23 SDTM domains + 9 ADaM datasets copied to `.xpt`,
Round 3.5's RELREC/SUPPDM the newest two readers of it), 6 Ext-Phase 4's
own, 1 the deliberately stale review entry — and 1 `UnterminatedString`,
`RISK005`'s unclosed quote). All 42 rules fire, each with at least one
verified near-miss beside it; every finding is explained above.
