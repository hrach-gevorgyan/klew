# Fixture logs

Hand-written SAS logs for testing the `--logs` path. **Not from a real SAS
run** — no fixture in this project has ever been executed (see
`docs/FIXTURES.md`). They are shaped like real logs and every line is
invented.

`abc001/` pairs with `fixtures/projects/abc001_study` by file stem:

| Log | What it holds |
|---|---|
| `01_sdtm_dm.log` | a clean run — nothing should be reported |
| `13_adam_adlb.log` | the three notes Klew treats as errors, plus a warning and two notes |
| `20_tlf_demog.log` | a real `ERROR:` and the step that stopped after it |

The middle one is the point. `MERGE ... repeats of BY values`, `Variable BASE
is uninitialized` and `Numeric values have been converted` are all `NOTE:`
lines in SAS. Each is how a program finishes green and produces a wrong
number, which is why Klew ranks them above the `WARNING:` on the line below.
