# Execution manifest

What each fixture project is *meant* to do in a real SAS session. Written by
reading the corpus, and not yet confirmed by running it — see the status note
at the top of `docs/FIXTURES.md`.

Klew never reads this directory. `fixtures/harness/` sits outside every
project, so nothing here appears in an audit.

| Project | Files | Meant to run? | Harness support |
|---|---|---|---|
| `simple_study` | 8 | end to end | yes |
| `clean_study` | 8 | end to end | yes |
| `messy_study` | 24 | end to end | no — needs more inputs |
| `broken_study` | 11 | **no, by design** | per-file, failure expected |
| `abc001_study` | 31 | partially | no — needs more inputs |

---

## simple_study — runs

One session. `01_setup.sas` assigns the librefs and programs 02–07 depend on
them persisting, so the programs cannot be run individually.

Reads `RAW.DEMOG` and `RAW.AELOG`, both built by `make_inputs.sas`.

Names `/data/study/...` literally. That hardcoded path is why HARD001 fires
on this project, so the harness creates the directory rather than changing
the fixture.

## clean_study — runs

Each program is independent: it `%include`s `config/study_setup.sas` itself,
by a path relative to the project root. `study_setup.sas` reads `STUDY_ROOT`
from the environment and aborts if it is unset, so the harness sets it.

Reads `RAW.DEMOG` and `RAW.AELOG`, same as `simple_study`.

## broken_study — must not run

Every file here is deliberately malformed, and a clean compile means the
fixture has stopped doing its job. `check_logs.mjs` inverts its verdict for
this project: a log with no errors is a failure.

Three of the eleven are not runnable as SAS at all and can only be checked by
the lexer and parser:

- `not_really_sas.sas` — not SAS source
- `truncated.sas` — cut mid-token
- `latin1_program.sas` — tests the encoding fallback, not execution

The rest are single-defect programs — `missing_mend.sas`,
`unterminated_string.sas`, `unterminated_comment.sas`, `missing_include.sas`,
`duplicate_macro_def.sas`, `infinite_recursion.sas`, `unresolvable.sas`,
`empty_program.sas`.

`infinite_recursion.sas` must never be run unattended. It is what it says.

## messy_study — not yet runnable

Needs input tables `make_inputs.sas` does not build:

`RAW.ENROLL`, `RAW.LABS`, `RAW.VITALS`, `DICT.MEDDRA_MAP`, `REF.LB_RANGES`,
`REF.LB_UNITS`, `SDTM2.DM`

Nothing about the programs is known to prevent execution; the inputs are
simply missing. Building them is the next piece of work.

## abc001_study — partially runnable at best

Needs a substantially larger input database:

`RAW.AE`, `RAW.DEMOG`, `RAW.DEVIATIONS`, `RAW.DISPOSITION`, `RAW.EXPOSURE`,
`RAW.LABS`, `RAW.RANDOM`, `RAW.VITALS`, `DICT.MEDDRA_PT`, `DICT.WHODRUG`,
`REF.AE_SOC_ORDER`, `REF.CTCAE_GRADES`, `REF.ENDPOINT_CONTROL`,
`REF.LAB_RANGES`, `REF.LAB_UNITS`, `ADHOC.REVIEW_SNAPSHOT`

Some of it will not run whatever inputs exist, and that is deliberate. The
project contains a circular macro pair (`m_derive_shared.sas` and
`m_lookup.sas` call each other) and dataset names assembled at run time that
Klew reports as unresolvable. Those are the point of the fixture. Execution
here is worth doing per program, to confirm the *resolvable* lineage, not as
an end-to-end run.
