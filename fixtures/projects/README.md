# Project fixtures

> **Not executed.** No file here has been run through SAS; all of it was
> validated by reading. It is illustrative input for Klew's parser, not working
> clinical code. See [fixtures/README.md](../README.md) for what that means and
> what remains to be done.

Category 5 of `docs/FIXTURES.md`. Whole projects, not single-construct files.

All content is written from scratch. Nothing here derives from a real study:
the domain shapes (SDTM DM/AE/VS/LB, ADaM ADSL/ADAE/ADVS/ADLB/ADTTE) are the
public CDISC standards, the derivations are the simplest ones that produce the
structure being tested, and every name, path and value is neutral — study
`ABC-001`, compound `DRUGX`, sites `SITE01`, subjects `ABC-001-0001`.

## `simple_study/` — the golden baseline

Eight programs, one clean chain, everything literal:

```
                    ┌──► ADAM.ADSL ─┬──► ADAM.ADAE ──► t_ae_summary.rtf
RAW.DEMOG ─► SDTM.DM ┘               └──► l_subjects.rtf
RAW.AELOG ─► SDTM.AE ────────────────┘
WORK.FORMATS (catalog) ──► used by 07
```

Deliberately easy, so the expected graph can be hand-written and checked by
eye. If Klew cannot get this exactly right, nothing else matters.

- Every dataset reference is a literal name. Resolution is `Literal`
  throughout and `resolution_coverage` must come out at exactly 1.0.
- The two `%let` values are never used to build a dataset name, so no
  reference is even `ResolvedMacroVar`.
- No macros defined, none called, no `%include`.
- Three bare WORK datasets exist on purpose (`ae_sorted`, `adae_teae`,
  `ae_counts`, `dm_listing`) — normalization to `WORK.NAME` fails here first.
- Program 05 reads `ADAM.ADSL` through a `merge` with `keep=`, which must be
  stripped without losing the reference.
- Program 00 defines three formats; program 07 uses them. That is a real
  dependency edge with no dataset involved.

`expected/graph.json` and `expected/findings.json` are hand-written in Phase 4
by reading the SAS — never generated from Klew's own output.

## `clean_study/` — the false-positive control

Seven files of deliberately good clinical SAS, with every rule's trigger
present in a legitimate form: paths centralised in one config file, thresholds
that come from the SAP and say so, boilerplate headers that must not count as
duplication, a second read of a dataset that is deliberate and commented, and a
macro invoked indirectly as `%&report`.

The bar is **no finding above Info**. See `clean_study/README.md` for the
rule-by-rule reasoning. This is the fixture that decides whether the tool is
usable: a checker that cries wolf on good code gets switched off in a week.

## `messy_study/` — the realistic case

Eighteen programs and six shared macros. This is what the tool actually has to
survive. Every trait below is deliberate and should be findable in the report:

| Trait | Where |
|---|---|
| Circular `%include` | `mstd_setup.sas` ↔ `mstd_util.sas` include each other |
| Single point of failure | `%derive_flags` called from 05, 06, 07, 08; `ADAM.ADSL` read by almost everything |
| Dead macro | `%legacy_flags` in `m_unused_legacy.sas` — defined, never called |
| Duplicated block | The severity recode is verbatim identical in `06_adam_adae.sas` and `07_adam_advs.sas` |
| Hardcoded paths | `C:\studies\...` in `mstd_setup.sas` and `13_listing_ae.sas`, `\\fileserver\...` in the libname |
| Hardcoded thresholds | ALT/AST/BILI cutoffs in `08_adam_adlb.sas` |
| Unresolvable lineage | `09_adam_adtte.sas` takes its input *and* output names from a control table via `call symputx` |
| Undefined macro variable | `&maxfup` in `09_adam_adtte.sas` is never assigned anywhere |
| External reference | `15_run_all.sas` includes a macro on a shared drive — mark external, do not follow |
| Redundant sort | `02_sdtm_ae.sas` and `13_listing_ae.sas` each sort the same data twice by the same keys |
| Inconsistent documentation | 01, 05, 14 have full headers; 02, 03, 04, 06, 07, 08 have none; 16 has nothing at all |
| Undocumented ad-hoc code | `16_adhoc_20240115.sas` — one-letter dataset names, no whitespace, no header |
| Reads outside the project | `dict.meddra_map`, `ref.lb_ranges`, `ref.lb_units`, `control.analysis_config` are read but never written here |
| QC pattern | `14_qc_adsl.sas` re-derives ADSL from SDTM and `proc compare`s it against production — the QC copy must not read `ADAM.ADSL` |
| Runtime code generation | `17_driver_call_execute.sas` builds the entire SDTM layer with `call execute` over a control table — the produced datasets are unknowable and Klew must say so, not report that the program touches nothing |
| Log redirection | `proc printto` in `17` — the log path is an output the report should know about |
| External data entry | `18_import_external.sas` reads an Excel workbook with name literals (`'Site Enrollment'n`) and a CSV via `proc import` |
| Libref aliasing | `SDTM` and `SDTM2` point at the same physical path in `18` — `SDTM.DM` and `SDTM2.DM` are one dataset, and reporting two fragments the graph invisibly |

Expectations for this project accumulate per phase rather than arriving at
once; it is too large to hand-write completely up front.

## `broken_study/` — the survival test

Eleven files, each broken a different way. Klew must emit diagnostics, produce
a partial result, and never crash (`CONSTRAINTS.md` C4).

| File | Break | Expected |
|---|---|---|
| `unterminated_string.sas` | `title "…;` never closed | `UnterminatedString`; the two steps below must not vanish silently |
| `unterminated_comment.sas` | `/*` never closed | `UnterminatedComment`; everything after is comment, and saying so is the finding |
| `missing_mend.sas` | `%macro` with no `%mend` | Second `%macro` opens inside the first; nesting reported |
| `duplicate_macro_def.sas` | Same macro defined twice | Last definition wins, as in SAS; keeping the first points calls at dead code |
| `infinite_recursion.sas` | `%ping`↔`%pong`, and `%self` calling itself | `RecursionLimitReached`, no stack exhaustion, no hang |
| `truncated.sas` | Ends mid-token, no trailing newline | Partial step recorded, `MissingStepTerminator` |
| `not_really_sas.sas` | Compiled binary named `.sas` | `UnreadableFile` or `EncodingFallback`, no tokens of consequence |
| `latin1_program.sas` | Valid SAS, Latin-1 bytes | `EncodingFallback`, then normal extraction — one bad encoding must not abort the project |
| `empty_program.sas` | Zero bytes | No diagnostic beyond nothing to do; must not divide by zero in metrics |
| `unresolvable.sas` | symput, `%sysfunc`, conditional `%let`, `&&ds&i`, undefined var | Every reference `Unresolvable` with the *correct* reason |
| `missing_include.sas` | Two `%include`s to nonexistent files, one external | Missing include reported; external one marked, not followed |

The point of this project is not extraction accuracy. It is that a run over it
finishes and produces a report.

## `abc001_study/` — realistic size

Fifty-one programs with the comment density, program length and structure of a
working study, so thresholds are set against something other than a toy. See
[its README](abc001_study/README.md).

## `tuv001_study/` — a whole study

A complete made-up Phase III oncology trial, protocol through submission
package: 102 programs, logs, outputs, QC and a declared `klew.toml`. Every rule
fires on it, each for a reason a clinical programmer would recognise. See
[its README](tuv001_study/README.md).
