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
| files | 31 |
| lines | 2,931 |
| macros | 47 |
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

programs/   01..05  SDTM         dm, ae, vs, lb, ex
            10..14  ADaM         adsl, adae, advs, adlb, adtte
            20..23  outputs      two tables, one shift table, one listing
            30..31  QC           adsl and adae, with PROC COMPARE
            90_run_all.sas       the driver
            91_adhoc_review.sas  in the folder, not in the driver
```

## What it is meant to exercise

Deliberate, and each is something Klew should have an opinion about:

- **Scale.** `13_adam_adlb.sas` is 586 lines with complexity 179 and nesting
  depth 7. It is long because lab analysis genuinely is: unit conversion,
  sex- and age-dependent reference ranges, CTCAE grading with per-parameter
  direction, shift categories, and Hy's law.
- **A macro library with real proportions.** 47 macros, of which 16 are never
  called — five of them in `m_legacy.sas`, the rest simply unused.
- **A four-level include chain**, so include resolution is tested past the
  depth a two-file fixture reaches.
- **A circular pair.** `m_lookup.sas` and `m_derive_shared.sas` include each
  other. RISK003 should find it.
- **Deliverables through wrapper macros.** Every table and listing is produced
  by `%export_table` / `%export_listing`, configured in `klew.toml`. Klew
  reports no deliverable it has not been shown how to recognise, so without
  that config this study appears to produce nothing.
- **A runtime-selected dataset.** `14_adam_adtte.sas` reads `&evtsrc`, chosen
  from a control table because the endpoint changed at amendment 2. Klew
  cannot resolve it and should say so rather than guess.
- **Partial QC.** ADSL and ADAE have QC programs; ADVS, ADLB and ADTTE do not.
  That gap is the fixture's reason for existing once QC coverage lands.
- **A correctly ordered driver.** RISK006 must stay silent here. The wrong
  order is tested by `fixtures/rules/RISK006_trigger/`.
- **Hardcoded paths**, in `study_setup.sas` and one in `91_adhoc_review.sas`
  pointing at somebody's home directory, which is what actually happens.

## What it is not

Not messy. It is a reasonably well-run study with the problems a reasonably
well-run study has. `messy_study` remains the pathological fixture — the two
answer different questions and both are kept.
