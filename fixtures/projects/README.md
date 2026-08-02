# Project fixtures

Category 5 of `docs/FIXTURES.md`. Whole projects, not single-construct files.

All content is written from scratch. Nothing here derives from a real study:
the domain shapes (SDTM DM/AE, ADaM ADSL/ADAE) are the public CDISC standards,
the derivations are the simplest ones that make a lineage chain, and every
name, path and value is neutral — study `ABC-001`, compound `DRUGX`, sites
`SITE01`, paths `/data/study/...`.

## `simple_study/` — the golden baseline

Six programs, one clean chain, everything literal:

```
RAW.DEMOG ──► SDTM.DM ──► ADAM.ADSL ─┐
                                     ├──► ADAM.ADAE ──► t_ae_summary.rtf
RAW.AELOG ──► SDTM.AE ───────────────┘
```

Deliberate properties, so the expected graph is small enough to hand-write:

- Every dataset reference is a literal name — resolution is `Literal` throughout
  and `resolution_coverage` must come out at 1.0.
- The two `%let` values (`studyid`, `cutoff`) are never used to build a dataset
  name, so no reference is even `ResolvedMacroVar`.
- No macros are defined and none are called. No `%include`.
- Two intermediate WORK datasets exist on purpose (`ae_sorted` in program 05,
  `adae_teae` and `ae_counts` in program 06) — bare names that must normalize to
  `WORK.AE_SORTED` and so on. If normalization is wrong the graph fragments here
  first.
- Program 05 reads `ADAM.ADSL` through a `merge` with a `keep=` dataset option,
  which must be stripped without losing the reference.

`expected/graph.json` and `expected/findings.json` are hand-written in Phase 4,
by reading the SAS — never generated from Klew's own output.

## `broken_study/` — the survival test

Six files, each broken a different way. Klew must emit diagnostics, produce a
partial result, and never crash (`CONSTRAINTS.md` C4).

| File | Break | Expected |
|---|---|---|
| `unterminated_string.sas` | `title "…;` never closed | `UnterminatedString`; recovery must not silently drop the two steps below it without saying so |
| `missing_mend.sas` | `%macro derive_flags` has no `%mend` | Nesting reported; the second `%macro` opens inside the first |
| `truncated.sas` | Ends mid-token, no trailing newline | Partial step recorded, `MissingStepTerminator` |
| `not_really_sas.sas` | Compiled binary with a `.sas` extension | `UnreadableFile` or `EncodingFallback`, no tokens of consequence |
| `unresolvable.sas` | `call symputx`, `%sysfunc`, conditional `%let`, `&&ds&i`, undefined var | Every reference `Unresolvable`, each with the *correct* reason — this file is the `UnresolvableReason` test |
| `missing_include.sas` | Two `%include`s to nonexistent files, one outside the project | Missing include reported; the external one marked external and not followed |

The point of this project is not extraction accuracy. It is that a run over it
finishes and produces a report.
