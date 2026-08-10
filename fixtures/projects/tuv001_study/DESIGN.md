# TUV-001 — design lock

Source of truth for every later phase. Nothing here comes from a real study —
written from scratch per `FIXTURES.md`. Neutral naming throughout: compound
`TUV`, sites `SITE01`…, subjects `TUV-001-0001`…

---

## 1. Study identity

| | |
|---|---|
| Study | TUV-001 |
| Phase | III |
| Design | Randomized (2:1), double-blind, placebo-controlled, multicenter, international |
| Indication | Locally advanced or metastatic non-small cell lung cancer (NSCLC), progressed on/after one prior platinum-based regimen |
| Investigational product | TUV, 200 mg oral tablet, once daily, continuous 21-day cycles |
| Comparator | Matching placebo, oral, once daily |
| Background therapy | None — monotherapy vs. placebo in the 2L+ setting |
| Randomization | 2:1 (TUV:Placebo), stratified by ECOG PS (0 vs. 1), prior lines of therapy (1 vs. ≥2), region (Asia vs. Rest of World) |
| Sample size | N=450 (300 TUV / 150 Placebo) |
| Sites / countries | ~60 sites, 12 countries |
| DSMB | Yes — periodic safety review; one planned interim analysis |

**Why NSCLC, 2L+, oral monotherapy vs. placebo:** a genuinely common, well-precedented real trial shape — RECIST 1.1 tumor assessments, ECOG performance status, CTCAE v5.0 grading, standard chemo-class AE profile — all well-documented enough to write realistically without inventing conventions. Oral dosing avoids infusion-reaction/PK-sampling complexity that would expand scope without adding anything Klew's parser cares about.

## 2. Endpoints

- **Primary:** Progression-free survival (PFS) by Blinded Independent Central Review (BICR), RECIST 1.1
- **Key secondary:** Overall survival (OS)
- **Other secondary:** Objective response rate (ORR), duration of response (DOR), disease control rate (DCR) — both BICR and investigator-assessed; safety and tolerability
- **Explicitly out of scope:** PK sampling, patient-reported outcomes/QoL — real endpoints in an actual NSCLC trial, cut here to keep the domain/dataset count bounded rather than exhaustive. Noted so it reads as a deliberate cut, not an oversight.

## 3. Visit schedule

Screening (Day -28 to -1) → Baseline/C1D1 → Day 1 of each 21-day cycle (safety labs, vitals, AE review) → tumor imaging (CT chest/abdomen/pelvis ± brain MRI) every 6 weeks through month 12, then every 9 weeks → End of Treatment → Safety follow-up (30 days post last dose) → Survival follow-up (every 12 weeks until death or study end).

## 4. SDTM domains (23 files)

Grounded in the real CDISC pilot's domain list, adapted for oncology (TU/TR/RS replace the pilot's Alzheimer's-specific QS domains). RELREC and SUPPDM added in Round 3 (`fixtures/projects/tuv001_study/README.md` "Round 3.5") — the original 21 covered every domain class but Relationship only through SUPPAE, and TU/TR's shared `TULINID` was a link nothing formalized:

| Class | Domains |
|---|---|
| Special-purpose | DM, SE, SV |
| Interventions | EX, CM |
| Events | AE, DS, MH |
| Findings | LB, VS, EG, SC, TU, TR, RS |
| Trial design | TA, TE, TI, TV, TS |
| Relationship | SUPPAE, SUPPDM, RELREC |

`SC` (Subject Characteristics) carries baseline biomarker/smoking status — relevant to NSCLC and gives the fixture a genuine baseline-characterization domain beyond vitals/labs.

## 5. ADaM datasets (9)

ADSL, ADAE, ADVS, ADLB, ADEG, ADCM, ADEX, **ADTTE** (one dataset, `PARAMCD` carrying PFS-BICR, PFS-INV, OS, DOR — standard ADaM practice, not four separate datasets), **ADRS** (disease response / best overall response, supports ORR/DCR).

## 6. TFL list (~26 outputs)

Real ICH E3 section numbers.

**14.1 — Disposition / demographics**
14.1.1 Subject disposition · 14.1.2 Demographics and baseline characteristics · 14.1.4 Analysis populations

**14.2 — Efficacy**
14.2.1 PFS (BICR), primary analysis · 14.2.1F PFS Kaplan-Meier · 14.2.2 OS · 14.2.2F OS Kaplan-Meier · 14.2.3 ORR · 14.2.4 DOR · 14.2.5 PFS subgroup analysis · 14.2.5F PFS forest plot · 14.2.6 Best % change from baseline · 14.2.6F waterfall plot

**14.3 — Safety**
14.3.1 Overall AE summary · 14.3.2 AEs by SOC/PT · 14.3.3 AEs by CTCAE grade · 14.3.4 Treatment-related AEs · 14.3.5 Serious AEs · 14.3.6 AEs leading to discontinuation · 14.3.7 Deaths · 14.3.8 Lab shift table (grade 3/4) · 14.3.9 Vital signs summary · 14.3.10 ECG/QTc summary

**16 — Listings**
16.2.1 Discontinuations · 16.2.4.1 Concomitant medications · 16.2.7.1 Serious adverse events · 16.2.7.2 Deaths

## 7. Folder layout (confirmed)

```
tuv001_study/
├── DESIGN.md            this file
├── pgm/
│   ├── config/           study_setup.sas, study_formats.sas
│   ├── macros/           shared macro library
│   ├── drivers/          run_sdtm.sas, run_adam.sas, run_tfl.sas, run_all.sas
│   ├── sdtm/
│   ├── adam/
│   ├── tfl/
│   ├── qc/{sdtm,adam,tfl}/
│   ├── adhoc/            dated one-off requests
│   └── archive/          superseded programs
├── docs/
│   ├── protocol/  sap/  crf/  ib/  dmp/  dsmb/  specs/  randomization/
├── data/
│   ├── raw/  sdtm/  adam/  qc/
├── output/
│   ├── tables/  listings/  figures/  logs/
└── submission/            eCTD package, assembled last
```

As-built, not as originally planned above this table: `reviewers-guide/`
under `docs/` was cut — cSDRG and ADRG are real FDA-required documents with
one correct home, `submission/.../tabulations/sdtm/csdrg.pdf` and
`.../analysis/adam/datasets/adrg.pdf`, which is where they were built.
A second, working-copy reviewers-guide under `docs/` would be a duplicate
nothing in a real study keeps. `archive/` moved from the study root to
`pgm/archive/`, alongside the new `pgm/adhoc/` it was built with — both
hold *programs*, so both sit under `pgm/` with the rest of them.

Single production-state snapshot — no dev/validation/production environment split modeled, since Klew audits a finished codebase, not a workflow mid-flight (matches `abc001_study`).

## 8. Build order

Design lock (this file) → clinical documents → SDTM → ADaM → TFL → QC → submission package → golden expectations + README. Each phase's programs reference names locked here; nothing downstream should need to rename something upstream.
