# TUV-001: the sample study

A complete, made-up Phase III cancer trial for trying Klew on: 102 SAS programs with
their logs, outputs, QC, protocol, plans and submission package.

**Everything here was written from scratch.** No client code, no real data, no real
paths or names. The programs have never been run in SAS.

```bash
klew audit fixtures/projects/tuv001_study \
  --logs fixtures/projects/tuv001_study/output/logs --output-dir klew-report
```

## The trial

TUV 200 mg tablets against placebo, 2:1, double-blind, in lung cancer after earlier
treatment. 450 patients, about 60 sites, 12 countries. The main result is
progression-free survival. Details are in [DESIGN.md](DESIGN.md).

## What is inside

| Folder | |
|---|---|
| `pgm/sdtm` | 23 SDTM programs |
| `pgm/adam` | 9 ADaM programs |
| `pgm/tfl` | 29 tables, listings and figures |
| `pgm/qc` | 11 QC programs |
| `pgm/drivers`, `pgm/macros`, `pgm/config` | What runs, shared code, setup |
| `pgm/adhoc`, `pgm/archive` | One-off requests and old versions, as every study collects |
| `pgm/transfer`, `submission` | Building the submission package, and the package |
| `docs` | Protocol, analysis plan, case report forms, specifications |
| `output` | Logs, tables, listings and figures |
| `klew.toml`, `klew-review.json` | Its settings, and findings somebody already reviewed |

## What Klew finds

**All 42 checks find something**, each for a reason a clinical programmer would
recognise. Good ones to look up in the report:

- **A rushed patch for the safety board** sets one patient's grade by hand and points
  at one person's laptop
  (`pgm/adhoc/2025_06_02_interim_dsmb_ae_patch.sas`).
- **A reissued lab result** overwrites SDTM directly instead of going back through the
  program that builds it (`pgm/adhoc/2025_02_10_lab_reissue_patch.sas`).
- **The run order is wrong**: `adtte.sas` runs before `adrs.sas`, whose data it reads
  (`pgm/drivers/run_adam.sas`).
- **A QC program started as a copy** of what it checks (`pgm/qc/adam/qc_adcm.sas`).
- **A table is 0 KB** (`output/tables/t_14_1_4_popn.rtf`).

[NOTES.md](NOTES.md) explains every finding, and how the study was built and
corrected. It is long, and written for people working on Klew.
