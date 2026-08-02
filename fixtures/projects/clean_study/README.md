# `clean_study/` — the false-positive control

> **Not executed.** These programs have never been run through SAS; they were
> validated by reading. They are written to look like good practice so the
> rules can be tested against it — treat them as a style reference, not as
> verified working code. See [fixtures/README.md](../../README.md) for the
> full status note.

Seven files of deliberately good clinical SAS. Everything the rules look for is
present here in a **legitimate** form.

Every other fixture asks "does Klew find the problem?". This one asks the
harder question: **does Klew stay quiet when there is no problem?** A rule that
fires here is a rule that will fire on every well-run study, and a tool that
cries wolf on good code gets switched off in a week.

## The bar

A run over this project should produce **no finding above Info severity**. Any
that appears is either a real defect in the fixture — fix the fixture — or a
rule that needs tuning before it ships.

## Near-misses, rule by rule

| Rule | The legitimate form present here | Must not fire because |
|---|---|---|
| `HARD001` hardcoded path | One path, in `config/study_setup.sas`, read from `STUDY_ROOT` | Paths are configuration, not derivation logic. Centralising them in one documented file is the correct pattern, and flagging it punishes the fix |
| `HARD002` hardcoded threshold | Age cut at 65, severity codes 1/2/3 | These come from the SAP and are commented as such. Not every literal in an `if` is a magic number |
| `DUP001` duplication | The four program headers share a structure; `01` and `02` both build `USUBJID` the same way | The shared text is boilerplate headers and a two-line idiom, below any sane token threshold. Normalisation must strip comments or this fires on every study |
| `DEAD001` dead macro | `%population_flags`, `%standard_output`, `%ae_body` | All three are called. `%ae_body` is called *indirectly* — passed by name to `%standard_output` and invoked as `%&report` — which is the case a call-graph built from literal `%name` tokens will miss |
| `DEAD002` written never read | `TFL` output, `WORK.AE_TABLE` | A final deliverable is the endpoint of the lineage, not an orphan |
| `RISK001` single point of failure | `ADAM.ADSL` read by two programs, `%population_flags` called once | Real, but far below any threshold. ADSL always has the highest fan-in in a study; the rule must not treat that alone as a defect |
| `RISK002` complexity hotspot | `04_adam_adae.sas` has branching in a `select` plus a compound `if` | Moderate complexity with a comment ratio well above the floor. The rule requires *both* conditions and this file only meets one |
| `EFF001` redundant sort | `01`, `02`, `03` each sort their output once; `04` sorts by a third key set | No dataset is sorted twice by the same keys with no intervening write. Sorting the same dataset by *different* keys is not redundant |
| `EFF002` repeated reads | `05` reads `WORK.TEAE` twice | Deliberate, and commented: one read produces severity counts, the other subject-level counts, which cannot come from the same table |
| `DOC001` missing header | Every file has one | — |
| `DOC002` undocumented macro | Both macros carry purpose, parameters, requirements and an example | — |
| `DOC003` low comment ratio | Comments explain *why* (SAP boundary, coding assumption, deliberate second read) | — |
| `TRACE001` unresolvable reference | `&studyid`, `&study_root`, `&n_safety` | All statically visible. `&study_root` comes from `%sysget` and *is* legitimately unresolvable — it should be reported at Info at most, because externalising the root path is the recommended practice |
| `TRACE004` read but never written | `RAW.DEMOG`, `RAW.AELOG` | Study inputs enter the project from outside. Every study has these and they are not defects |

## The two that are meant to be hard

`%ae_body` is invoked as `%&report` after being passed by name. A call graph
built by matching literal `%macroname` tokens will not see the call and will
report a dead macro. Getting this right means recognising that a macro name
passed as a parameter is a call — and if Klew cannot do that, `DEAD001` must
say "no direct call found" rather than "never called".

`&study_root` is unresolvable on purpose. Externalising the study root is the
recommended pattern, so it is the one place where `Unresolvable` is a sign of
good practice rather than a lineage gap. If `TRACE001` ranks this alongside a
dataset name pulled from a control table, the severity model is wrong.
