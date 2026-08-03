# Rule fixtures

Category 4 of `docs/FIXTURES.md`: one fixture that makes each rule fire, and
one near-miss that must not.

> **Not executed.** No file here has been run through SAS; all of it was
> validated by reading. See [fixtures/README.md](../README.md).

## The near-miss is the half that matters

Anyone can make a rule fire. The hard part is *not* firing on legitimate code,
and a rule without a near-miss is untested in the way that decides whether
anyone keeps the tool switched on. Each near-miss below contains the same
construct as its trigger, in a form that is fine:

| Rule | Trigger | Near-miss, and why it is fine |
|---|---|---|
| TRACE001 | Name from `call symputx` | A macro variable Klew *can* resolve |
| TRACE002 | `%include` of a UNC path | An include that resolves inside the project |
| TRACE003 | Call to a macro defined nowhere | A macro defined here, plus `%length`/`%sysfunc` — the macro language is not missing code |
| TRACE004 | Reads `raw.demog`, never written | Everything read is also produced here |
| RISK001 | Twelve dependents | Three dependents: real, nowhere near the threshold |
| RISK002 | Complexity 22, no comments | Same complexity, documented — the rule needs both |
| RISK003 | Two files including each other | A one-way include |
| RISK004 | Complex, undocumented, two years old | Just as old and complex, and explained |
| RISK005 | Unterminated string | An unknown PROC and an implicit step terminator: normal SAS |
| DUP001 | Same 60-token block in two files | A shared header and a two-line idiom |
| DEAD001 | Defined, never called | Called indirectly as `%&which` after being passed by name |
| DEAD002 | Written, never read | Written and then read |
| DEAD003 | `%let` never referenced | Used in a dataset name, inside a double-quoted string, and in an expression |
| HARD001 | `C:\`, UNC and `/data/...` paths | Paths built from an environment root; a relative include; `"mg/dL"` |
| HARD002 | `if aval > 120` | `> &alt_limit`; flags `0` and `1`; arithmetic outside a condition |
| MAINT001 | Eleven parameters | Five |
| MAINT002 | Six levels of nesting | Three levels, twice — depth is the maximum, not the total |
| EFF001 | Sorted twice by the same keys | Sorted twice by *different* keys, and once with `out=` |
| EFF002 | Four reads in one program | Two reads: a summary pass and a detail pass |
| EFF003 | `set X; if cond;` | `set X(where=…)`, and `if cond then …` which is not a subset |
| DOC001 | No comment in the first 20 lines | A header |
| DOC002 | Undocumented 19-line macro | The same macro documented, plus a six-line inline one that needs no header |
| DOC003 | 60 lines, no comments | The same length, explained as it goes |

## Layout

Most fixtures are a single file, `{RULE}_trigger.sas` and
`{RULE}_nearmiss.sas`. Five rules only mean something across several programs —
a fan-in of twelve, a circular include, a block duplicated between two files —
and those are directories of the same name.

`crates/klew-findings/tests/rule_fixtures.rs` runs each rule against both and
asserts it fires on one and not the other. A rule with no fixture fails that
suite rather than passing silently.
