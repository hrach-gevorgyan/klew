# Contributing to Klew

Klew is a draft maintained by one person. Small, well-scoped contributions are
welcome. For anything bigger than a bug fix, open an issue first.

**The most useful contribution is an example Klew gets wrong**: a few lines of
made-up SAS, what Klew said, and what it should have said. You do not need to
know Rust for that.

> **Never paste or attach real study code, data, logs or paths**, in an issue, a
> pull request or a screenshot. Klew's own report contains source code, so do not
> attach one from a real study either. Rewrite the pattern with invented names.

By taking part you agree to the [code of conduct](CODE_OF_CONDUCT.md). Security
problems go through [SECURITY.md](SECURITY.md), not an issue.

## Before you write any code

Read [`docs/CONSTRAINTS.md`](docs/CONSTRAINTS.md) first. It's short, and every
rule in it exists because of something specific about the environment Klew has
to run in — locked-down Citrix sessions, NDA-covered code, no admin rights, no
network. A change that looks like a straightforward improvement in isolation
(add a config-fetching HTTP call, add a small ML classifier, add a dependency
that pulls in `tokio`) is very likely to violate one of them. The rules are
not preferences.

Then read whichever of these the change actually touches — not all of them,
just what's relevant:

| Doc | When |
|---|---|
| `docs/ROADMAP.md` | Always — find the current phase gate before starting |
| `docs/ARCHITECTURE.md` | Anything crossing crate boundaries |
| `docs/DATA-MODEL.md` | Anything touching types in `klew-model` |
| `docs/SAS-PARSING.md` | Lexer or parser work |
| `docs/RULES-CATALOG.md` | Adding or changing a finding rule |
| `docs/TESTING.md` | Always — see below |
| `docs/GLOSSARY.md` | Naming anything user-facing |
| `docs/DECISIONS.md` | Before proposing an architectural change — check whether it's already been tried |

`docs/DECISIONS.md` is worth a special mention: it's a log, not a design doc,
and it includes the things that were tried and reversed, with why. Before
proposing something that touches an area with a history — review is one,
D044 through D056 — read the nearby entries first; that record exists so the
next attempt starts from what the earlier ones got wrong, not from scratch.

## Hard rules

1. **No network.** No `reqwest`, `hyper`, `ureq`, `tokio` net features, no
   telemetry, no update checks. CI fails if a networking crate appears in
   `cargo tree` for any platform.
2. **No AI/LLM in this codebase.** Analysis is parsing, graph traversal, and
   arithmetic. Finding text is template-generated from structured evidence.
3. **No panics on user input.** No `unwrap()`, `expect()`, or panicking
   indexing in any path that touches a parsed file.
4. **No silent skipping.** An unhandled construct emits a `ParseDiagnostic`.
   Never `.ok()` away a case that should be reported — a missed dataset
   reference produces a confidently wrong lineage graph, and that's worse
   than an obviously incomplete one.
5. **Every finding carries a `SourceSpan`.** No exceptions.
6. **No new dependency without discussion.** Open an issue first. Every crate
   is a constraint question, not just a `Cargo.toml` line.
7. **`schema_version` changes require a `docs/DECISIONS.md` entry.** The JSON
   output is a versioned public contract (C9).

## Setting up

```bash
git clone https://github.com/hrach-gevorgyan/klew.git
cd klew
cargo build --workspace
cargo test --workspace
```

Rust 1.89 or later (`rust-version` in the workspace `Cargo.toml`). Node is needed
only to run the report's own test, `viewer/smoke.mjs`.

Before sending a change, all of these need to be clean:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo tree --workspace --target all | grep -E "reqwest|hyper|ureq|tokio" || echo "network clean"
```

CI runs the same checks. The last one is what makes the "it cannot phone home,
here is the proof" conversation with an IT reviewer a five-minute one.

If you touched `viewer/`, also follow
[`viewer/README.md`](viewer/README.md#verifying-a-change), and open the report
and look at it. CI does not check for `unwrap()` or `expect()` on user input;
reviewers do.

## Tests come with the change, not after it

Tests are written in the same PR as the code, particularly for parser and
graph work — write the test first there. It proves the requirement was
understood before code gets built on a misreading.

**If you're adding a finding rule:** it needs two fixtures under
`fixtures/rules/` — one that triggers it, one deliberate near-miss that must
not. The near-miss is the one that actually matters; a trigger fixture alone
only proves the rule fires on the exact shape its author had in mind. Then
run it against `fixtures/projects/tuv001_study` — a whole synthetic study —
and read the output the way a statistical programmer would: is this row work,
or noise? That question, and reading a real report by hand, has found more
real defects in this project's history than every other method combined; a
passing fixture pair on its own never has.

**If you're touching a metric** (`klew-metrics`), it needs its own test
independent of any rule that reads it — a metric with no direct test is a
number nothing checks, and a wrong measurement looks exactly like a correct
rule.

**Assertions must be derivable, not recorded.** `assert_eq!(count, 9)` is only
a real test if you can say *why* it's 9 without having run the code. If the
number is just whatever the implementation happened to print when the test
was written, it's freezing a bug in place, not checking for one.

**Golden expectations are hand-written from reading the source**, e.g. the
`.sas` file being tested — never generated from Klew's own output. Generating
expectations from the tool under test just makes today's bugs permanent.

See [`docs/TESTING.md`](docs/TESTING.md) for the full picture: snapshot tests
for parser facts and finding text, `proptest` for the lexer's byte-for-byte
roundtrip invariant, `cargo-fuzz` for the lexer and parser
(`fuzz/fuzz_targets/`, run via `cargo +nightly fuzz run fuzz_lexer` /
`fuzz_parser`), and golden JSON for whole-project correctness.

## Style

- Prefer boring code. This runs in a regulated industry and gets read by
  skeptics — cleverness is a cost, not a virtue, here.
- No trait abstraction until there are two real implementations. No generics
  for one concrete case.
- Comment *why*, never *what*. A SAS quirk that looks like a bug, a deviation
  from a spec doc, a non-obvious algorithm choice — comment those. Don't
  restate what the code already says through its names.
- `thiserror` for error types. Parse problems
  are `ParseDiagnostic` values in the output, not `Err` — a broken file is
  data about the project, not a failed run.
- Newtypes for IDs (`FileId`, `EntityId`) — never a bare `u32` across an API
  boundary.

## Sending a change

- Fork, branch, make the change with its tests, run the checklist above.
- Keep the PR to one thing. A bug fix doesn't need a drive-by refactor riding
  along with it — unrelated changes just make the actual fix harder to
  review.
- Write the commit message and PR description around *why*, not a restatement
  of the diff — the diff already says what changed.
- If a doc and the code disagree, or you're not sure a change fits one of the
  hard rules above, open an issue and ask before writing code. That's cheaper
  for everyone than a PR that has to be reworked or declined.

## What never gets committed

This repo is public. Never commit client code, real study data, real file
paths, or company names. Every fixture under `fixtures/` is written from
scratch for the shape it needs to exercise — never sanitized from a real
file, because sanitization is exactly the kind of thing that misses one
field.

## Your contribution and the license

Klew is free to use and not free to sell, and its author offers paid licenses to
people who want to sell it ([LICENSE](LICENSE)). For that to work, the author
must be able to license all of the code. So by sending a contribution you
confirm that:

- you wrote it, or have the right to submit it, and your employer does not own it
  or has agreed;
- you keep your copyright, and give Hrach Gevorgyan a permanent, worldwide,
  royalty-free right to use, change and distribute it as part of Klew under any
  license, including paid ones;
- you are not owed payment for it.

If that does not suit you, an issue describing the problem is just as welcome.
