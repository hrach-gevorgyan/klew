# TESTING

Klew runs on codebases you will never see, in environments where you cannot collect crash reports or telemetry. The test suite is the only safety net. Treat it accordingly.

---

## The failure mode that matters most

**Silent omission.** A crash is visible and reportable. A lineage graph missing three dataset references *looks authoritative and is wrong* — and someone may make a regulatory statement based on it.

Every parser test must check not only "did it extract the right things" but "did it extract *everything*, or emit a diagnostic for what it missed."

Design principle: **it is always better to emit a diagnostic than to quietly skip.**

---

## What actually finds defects

Measured over this project's history, by what exposed each one:

| Method | Defects found |
|---|---|
| A `RULES/{ID}_trigger.sas` fixture | **0** |
| Reading a rule against a realistic study | ~15 |
| Reading the report as the person it lands on | 8 |
| Grepping for one *shape* across all rules | ~6 |

A trigger fixture has never found a defect and structurally cannot. It is
written by the same person, in the same sitting, to make one rule fire. It
proves the detector works on the shape its author imagined. It says nothing
about what the rule does to code nobody wrote for it.

Keep writing them — they catch regressions, which is a different job. But do
not mistake a green trigger/near-miss pair for a working rule.

### The four causes, and what to do about each

**1. Validation against code written to be validated.**
Run every rule against `tuv001_study` before calling it done. That fixture is
a whole study, protocol through submission, built for plausibility first —
whatever it finds is found, not planted, with one exception: a small,
documented set of curated real-world cases (`fixtures/projects/tuv001_study/README.md`,
"Ext-Phase 4") closes the gap to all 42 rules firing, the property
`xyz001_study` used to hold. Every rule needs positive + near-miss fixtures
under `fixtures/rules/` *and* to survive contact with a whole study; neither
alone finds real defects.

**2. Nobody read the output as its reader.**
`.lst` used for both a SAS destination and a clinical listing; `&ORIENT`
reported as a conflicting option value; a remedy telling a programmer to add
code already on their screen. Every one was obvious on sight to a statistical
programmer and invisible in the Rust. See the review protocol below.

**3. Assertions that record rather than check.**
`assert_eq!(adlb.errors, 9)` where 9 was whatever the code printed. When the
classification was wrong, the test defended it. Every number in an assertion
must be derivable from the requirement, with a comment saying how.

**4. Measurements with no test of their own.**
`comment_ratio` was only ever exercised through DOC003. For as long as both
existed it counted no file header, so the best-documented programs scored
worst — and the metric and the rule each looked fine. A metric needs a direct
test with a hand-worked expected value.

---

## The review protocol

The single highest-yield activity. Run it on a rule when it is written, and on
the whole report before a phase gate.

For each finding on `tuv001_study`:

1. **Open the code it points at.** Not the rule — the SAS.
2. **Ask: is this work, or noise?** Would a programmer act on it, or argue
   with it? If they would argue, they are usually right.
3. **Read the remedy as the person who has to do it.** Does it ask for
   something already done? Something that is not theirs? Something impossible?
4. **Check the count.** "3 programs" — name all three. A row that cannot be
   named is a row that was not checked.
5. **Ask what the rule did not say.** The `VAR` narrowing on `PROC COMPARE`
   was missing for months; the finding looked complete because what was absent
   left no trace.

Record the verdict per finding: real / mis-worded / artefact / gap. An artefact
is a bug in the rule. A gap is a bug too, and harder to see.

---

## Test layers

### 1. Unit tests — pure functions
`[SAFE]` — metrics math, normalization, resolution logic.

Hand-compute expected values. If cyclomatic complexity of a fixture is 7, assert 7, and write the count out in a comment so a reviewer can verify.

### 2. Snapshot tests — `insta`
The primary regression net for parser facts and findings.

```
tests/snapshots/
├── lexer__tokens_nested_macro.snap
├── sas__facts_proc_sql.snap
├── findings__dup001_clone_group.snap
```

Any change to extraction or finding text shows up as a snapshot diff. Review every diff deliberately — accepting snapshot changes without reading them defeats the purpose entirely.

### 3. Property tests — `proptest`

**The critical property:** lexer output reconstructs input byte-for-byte.

```rust
proptest! {
    #[test]
    fn lexer_roundtrip(input in ".*") {
        let tokens = lex(&input);
        let reconstructed: String = tokens.iter()
            .map(|t| &input[t.span.byte_range()])
            .collect();
        prop_assert_eq!(input, reconstructed);
    }
}
```

If this holds, every span downstream is trustworthy. If it doesn't, nothing is.

Other properties:
- Normalization is idempotent: `norm(norm(x)) == norm(x)`
- Graph construction is deterministic: same input, byte-identical `audit.json`
- Every finding's spans point inside a real file at real line numbers

### 4. Fuzzing — `cargo-fuzz`
**Non-negotiable.** The parser will meet binary files, truncated files, 50MB single-line files, and invalid UTF-8 on machines you will never see.

```
fuzz/fuzz_targets/
├── fuzz_lexer.rs
├── fuzz_parser.rs
```

Requirement: no panic, no hang, no unbounded memory on any input. Run before every release. Add any crash found as a permanent regression fixture.

### 5. Golden graph tests
Hand-authored expected `audit.json` per fixture project.

```
fixtures/projects/simple_study/
├── programs/
└── expected/
    ├── graph.json         # hand-written
    └── findings.json      # hand-written
```

These are laborious to write and are the highest-value tests in the suite. They are the only thing that catches "the graph is subtly wrong but nothing crashed."

Write them by hand, from reading the SAS. Never generate them from Klew's own output — that just freezes in whatever bugs exist.

### 6. Whole-study review
Run against `tuv001_study` before each release, and against a real study wherever somebody is permitted to do that on their own machine. Real code never enters this repository. Manually review every finding. Track the false-positive rate as a number over time; if it climbs, tune before shipping.

---

## Coverage expectations

| Crate | Target | Why |
|---|---|---|
| `klew-model` | serde round-trip on every type | It's the contract |
| `klew-lexer` | ~95% | Highest risk of silent breakage |
| `klew-sas` | ~90% | Complex, error-prone |
| `klew-graph` | ~90% | Correctness is invisible if wrong |
| `klew-metrics` | ~95%, **each measure tested directly** | A wrong measurement looks exactly like a correct rule |
| `klew-findings` | 100% of rules, **each read as output on `tuv001_study`, where every rule fires** | Every rule needs positive + near-miss, and neither finds real defects |
| `klew-report` | ~70% | Rendering, verified manually |
| `klew-cli` | ~50% | Thin orchestration |

Coverage percentage is a weak signal on its own. A rule with 100% line coverage and no near-miss test is untested in the way that matters.

---

## Required fixture categories

What the corpus covers:

**Lexer edge cases**
- Nested `/* /* */ */` comments
- `* comment ;` statement-style comments
- Unbalanced quote in a comment
- Datalines containing semicolons and quotes
- Macro var inside double quotes vs. single quotes
- `&&double.&resolution`
- Latin-1 encoded file
- File with no trailing newline
- Empty file
- Binary file with `.sas` extension
- Very long single line

**Parser edge cases**
- Data step with no `run;` followed by another data step
- Macro containing multiple data/proc steps
- Nested macro definitions
- `%include` chain three levels deep
- `%include` pointing outside the project
- Unknown PROC
- PROC SQL with nested subqueries and joins
- `data _null_;`
- Multiple output datasets with options: `data a(drop=x) b(keep=y);`
- `merge` with `by` and `in=` options

**Resolution cases**
- `%let` resolving cleanly
- `%let` inside `%if` (unresolvable)
- `call symput` (unresolvable)
- Undefined macro variable
- Partially resolvable: `&prefix._adsl`

**Findings cases**
- One fixture per rule that triggers it
- One near-miss per rule that must *not* trigger it

**Whole projects**
- `simple_study` — clean, fully resolvable, golden graph
- `clean_study` — good code; no rule above Info may fire
- `messy_study` — macros, includes, some unresolvable, duplication
- `broken_study` — deliberately malformed files; must produce a partial report without crashing
- `abc001_study` — realistic size
- `tuv001_study` — a whole Phase III study; every rule fires

---

## CI

`.github/workflows/ci.yml` runs on every push to `main` and every pull request,
on Linux and Windows: formatting, clippy, the whole test suite, the networking
ban for every platform (constraint C1), and the viewer harness against every
study. A second job builds with the oldest Rust version `Cargo.toml` promises.

`.github/workflows/fuzz.yml` runs both fuzz targets nightly for ten minutes each.

Before a release, also run `cargo audit` and `./scripts/shipped-crates.sh`.

---

## What not to test

- Exact HTML output — verify manually; snapshotting a UI bundle produces noise
- Third-party crate behaviour
- Performance in unit tests — use separate benchmarks

---

## Safety rules for fixtures

Fixtures are written from scratch and committed to a public repository. Before anything goes in:

- No real study identifiers, protocol numbers, or compound names
- No client or company names
- No real subject data, even fabricated-looking values from a real file
- No real file paths from a work environment
- No comments containing names, emails, or internal system references
- Rewrite, don't just find-and-replace — structure alone can identify a study

There is no "when in doubt": never start from a real file.

---

## The viewer

`viewer/app.js` is half the product and, until D024, had no execution coverage
at all. A `ReferenceError` in one renderer shipped a report with a single tab
while every Rust test passed, because nothing in the suite runs JavaScript.

```bash
klew audit fixtures/projects/abc001_study --output-dir report/abc001
node viewer/smoke.mjs report/abc001/audit.json
```

It renders every menu against a real `audit.json` under a stub DOM and fails on
any throw. Run it after touching `viewer/app.js`, and against more than one
fixture — `clean_study` and `broken_study` exercise the empty and degraded
paths that the realistic fixture does not.

Two things it taught, both worth keeping in mind when extending it:

- **Only the first tab renders on load.** The rest render on click, so the
  stub has to fire the handlers. The first version did not, reported `ok`
  against a deliberately broken renderer, and proved nothing about the views
  it had not opened.
- **The stub has to be faithful.** Missing `value` on an input made two
  healthy views look broken. A false alarm costs as much trust as a missed
  failure.
