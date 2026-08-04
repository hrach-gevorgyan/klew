# abc001_study — the realistic-scale fixture

**STATUS: none of this SAS has been executed.** Every file was written by hand
for Klew's test corpus and validated by reading only. It is plausible clinical
SAS, not proven clinical SAS. Before the v1.0 gate the whole corpus needs a
pass through a real SAS session — see `fixtures/README.md`.

**Nothing here comes from a real study.** No client code, no real study data,
no real paths, no company names. `ABC-001` is invented, and so is every
subject, site, dictionary and reference table it refers to.

## Why it exists

The other fixture projects are small and targeted: each exists to trigger or
not-trigger a specific rule. That makes them good tests and bad calibration.
`messy_study` averages thirty lines per program; a real ADaM program runs two
to eight hundred. Every threshold in Klew was tuned against that, which means
tuned against nothing (D020).

This fixture reproduces the *shape* of a real study so thresholds can be set
against something with the right proportions.

| | value |
|---|---|
| SAS files | 51 |
| lines | 3,999 |
| macros | 47 |
| SDTM domains | 9 |
| ADaM datasets | 9 |
| deliverables | 17 |
| run logs | 35 |
| largest program | `13_adam_adlb.sas`, 586 lines, complexity 179 |
| ADaM programs | 149–586 lines |
| `%include` depth | 4 levels |

## Shape

```
config/     study_setup.sas      libraries, constants, cut-off
            study_formats.sas    proc format

macros/     m_core.sas           -> m_dates.sas -> m_dateutil.sas
                                 -> m_flags.sas
            m_report.sas         -> m_report_style.sas -> m_report_titles.sas
            m_stats.sas          summary statistics, KM, Cox, ANCOVA
            m_lookup.sas         <-> m_derive_shared.sas   (circular, deliberate)
            m_legacy.sas         nothing calls any of it

programs/   01..09  SDTM         dm ae vs lb ex cm mh ds eg
            10..18  ADaM         adsl adae advs adlb adtte adcm adex adeg addisc
            20..29  tables       demographics, disposition, exposure, AE
                                 summary, AE by severity, deaths, lab shift,
                                 QTcF outliers, and one figure
            30..34  QC           adsl adae adex adeg disposition
            40..42  listings     conmeds, discontinuations, and a transfer
            90_run_all.sas       the driver
            91_adhoc_review.sas  in the folder, not in the driver

output/     the deliverables themselves: .rtf, .lst, .png, .pdf, .xpt
logs/       one .log per program, from the run that produced output/
```

`output/` and `logs/` hold no SAS. They are there so layout detection has
something to recognise, and so the fixture looks like a study directory rather
than a code directory — Klew reads the file names, never the contents.

## What it is meant to exercise

Deliberate, and each is something Klew should have an opinion about:

- **Scale.** `13_adam_adlb.sas` is 586 lines with complexity 179 and nesting
  depth 7. It is long because lab analysis genuinely is: unit conversion,
  sex- and age-dependent reference ranges, CTCAE grading with per-parameter
  direction, shift categories, and Hy's law.
- **ADSL fan-in.** Eight ADaM programs join to it, which is what a
  subject-level dataset is for. RISK001 must stay silent on it and must still
  fire on `%ASSERT_EXISTS`, which 32 places call and nothing about the study's
  design requires.
- **A macro library with real proportions.** 47 macros, 11 never called —
  five in `m_legacy.sas`, the rest simply unused.
- **A four-level include chain**, so include resolution is tested past the
  depth a two-file fixture reaches.
- **A circular pair.** `m_lookup.sas` and `m_derive_shared.sas` include each
  other. RISK003 should find it.
- **Deliverables through wrapper macros.** Tables and listings go out through
  `%export_table` / `%export_listing`, the figure through `%style_open`, all
  three named in `klew.toml`. Klew reports no deliverable it has not been
  shown how to recognise, so without that config this study appears to produce
  nothing.
- **An empty table that is still a deliverable.** `26_tlf_deaths.sas`
  produces `t_14_3_4_death.rtf` with one row saying no deaths occurred. A
  shell in the SAP and absent from the outputs reads as an oversight, and a
  reviewer cannot tell "no deaths" from "nobody ran it". An output that exists
  and is empty is a different thing from an output that is missing, and only
  one of them is a finding.
- **One deliverable whose lineage cannot be verified.** The Kaplan-Meier
  figure is drawn from `work.km`, written by `%km_estimates(out=&out)`. The
  name is a macro parameter, so the chain from `adam.adtte` to the figure
  breaks at the macro and Klew reports the figure as not traceable. It is the
  only one of the seventeen, and it is correct: real studies route half their
  derivations through macros like this, and pretending the chain is whole
  would be the more comfortable lie.
- **A program nothing runs that produces a deliverable.**
  `42_transfer_adam.sas` builds the sponsor transfer and is not in the driver,
  so the `.xpt` files in `output/` are from whenever somebody last remembered
  to run it by hand. DEAD004 exists for this.
- **A runtime-selected dataset.** `14_adam_adtte.sas` reads `&evtsrc`, chosen
  from a control table because the endpoint changed at amendment 2. Klew
  cannot resolve it and should say so rather than guess. It is the study's
  only genuine TRACE001, the other twenty-two having been macro parameters
  inside their own macro bodies (D037).
- **Partial QC.** ADSL, ADAE, ADEX, ADEG and disposition have QC programs;
  ADVS, ADLB, ADCM and ADTTE do not. That gap is what QC coverage reports.
- **A QC comparison with a tolerance.** `33_qc_adeg.sas` sets
  `criterion=1e-8` because the two averaging routes differ in the last place.
  The reason is written in the program, and QC020 reports it anyway — a
  criterion is a tolerance whether or not it is justified, and the
  justification belongs somewhere a reviewer can read it.
- **A correctly ordered driver.** RISK006 must stay silent here. The wrong
  order is tested by `fixtures/rules/RISK006_trigger/`.
- **Hardcoded paths**, in `config/study_setup.sas` where they belong, and one
  in `91_adhoc_review.sas` pointing at somebody's home directory, which is
  what actually happens. With the layout known, only the second is reported.

## The logs

`logs/` holds one file per program, written to match what these programs would
produce. Most are clean — a corpus where every log is dirty cannot show that a
clean run reports nothing.

The interesting ones:

- `13_adam_adlb.log` carries eight distinct patterns, including five that SAS
  calls `NOTE:` and Klew ranks Critical: an uninitialized variable twice, a
  many-to-many merge, a division by zero, and an invalid argument. Not one
  `ERROR:` among them, which is the point.
- `21_tlf_ae_summary.log` has a real `ERROR:` and a step that stopped, and the
  table was written anyway — 118 records of a table built from a failed step.
- `22_tlf_lb_shift.log` reads zero observations, because ADLB came out empty
  in `13_adam_adlb.log`. The failure propagates and the two logs together
  show it.
- `29_figure_km_pfs.log` has a point outside the axis range, which is the
  quiet kind: the figure is produced, looks fine, and is missing a subject.

Run with .

## The evidence a run leaves

`output/` and `logs/` together carry one case for each of the RUN rules, and
one only — a fixture where every program is missing its log proves nothing
about a rule that fires on absence.

- **RUN001, a program with no log.** `42_transfer_adam.sas` and
  `91_adhoc_review.sas`. Neither is in the driver, so neither ran in the
  production session, and the finding agrees with DEAD004 rather than
  repeating it: one says nothing runs this, the other says nothing shows it
  ran. Setup and the ten macro files have no log either and are not reported.
- **RUN002, a comparison with no listing.** Four of the five QC programs kept
  their `.lst`; `34_qc_disposition.sas` did not. Its comparison ran and the
  only record of what it found is a return code nobody kept.
- **RUN003, an orphaned log.** `logs/12_adam_vs.log`. The program was renamed
  to `12_adam_advs.sas` at the amendment and the old evidence stayed behind,
  so the folder holds two logs for one program and the one a reviewer opens is
  whichever sorts first.
- **RUN004, an empty file.** `output/t_14_3_5_lbshift.lst`, zero bytes. This
  one ties to the logs: `13_adam_adlb.log` shows ADLB came out with zero
  observations, `22_tlf_lb_shift.log` shows the shift table read zero rows,
  and the listing was created anyway. Three files, one failure, and only the
  third is visible to somebody checking that the outputs are all there.
- **RUN006, a deliverable with no file.** `27_tlf_eg_qtc.sas` writes
  `t_14_3_6_qtc` and nothing of that name is in the folder. The program ran --
  its log is there and clean -- so the table went somewhere else, and the
  shell is missing from what ships.
- **RUN007, a file nothing here builds.** `csr_tables_abc001.pdf` and
  `f_14_2_2_lbbox.png`. The first is the legitimate case, assembled outside the
  study; the second is a figure whose program is gone. Klew cannot tell them
  apart, which is why the rule is Info and phrased as a question -- and why
  both are here rather than only the suspicious one.
- **RUN005, a program with no code**, is not exercised here. `broken_study`
  holds two, which is where an emptied-out file belongs.

## What it is not

Not messy. It is a reasonably well-run study with the problems a reasonably
well-run study has. `messy_study` remains the pathological fixture — the two
answer different questions and both are kept.
