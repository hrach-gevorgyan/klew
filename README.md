# Klew

Local-first static analysis for clinical programming codebases written in SAS.

**Pinnacle 21 checks your data. Klew checks your code.**

> **Draft — not a finished release.** Klew is a work in progress, published so
> it can be read and tried. It has only been run against the synthetic studies
> in [`fixtures/`](fixtures), the test programs have never been executed in a
> real SAS session, and output, rules and the JSON format can still change.
> Do not rely on it as validation evidence.

A *clew* is Ariadne's thread — what traces you back out of a labyrinth, and the
origin of the word "clue." SAS's macro layer makes a codebase into exactly that
kind of maze: the text on disk is not the code that runs, and tracing a dataset
back to where it was built means following references through macros that may
or may not resolve statically. Klew follows that thread as far as it can, and
says plainly where it can't.

## What it does

Point Klew at a study folder. It parses every `.sas` program, builds a lineage
graph of what reads and writes what, and reports:

- **Findings** — duplicated logic, unresolvable references, datasets built by
  more than one program, checking programs that look copied from what they
  check, and 38 other rules, each backed by a real pattern from clinical
  programming, not a guess at what might be wrong.
- **Lineage** — for any dataset or output, what has to run to produce it, and
  what depends on it. `klew impact ADAM.ADSL` answers "what breaks if this
  changes" directly.
- **Honest uncertainty** — every reference Klew reports carries how confidently
  it was resolved: literal, resolved through a macro variable, partially
  resolved, or unresolvable. An unresolvable reference is reported as a
  finding, not silently dropped. "These twelve references could not be
  verified" is more useful, and more honest, than a lineage graph that looks
  complete and isn't.

The output is a self-contained HTML report — open it in any browser, offline,
nothing to install — a versioned JSON for anything else that wants to read
the same data, and an Excel workbook to actually review from: one row per
finding, a status dropdown, and the same shared-drive workflow teams already
use for a P21 issue tracker.

## Why it's built this way

Clinical programming happens in locked-down conditions: shared Citrix
sessions with no local admin rights, NDA-covered code that cannot leave the
machine, no GPU, restricted or absent internet, and an IT security review that
has to be able to say yes. Klew is built for that user, not around it:

- **No network, ever.** No telemetry, no update checks, no phoning home of any
  kind — checked in CI by scanning `cargo tree` for networking crates.
- **No AI.** Every finding is template text generated from structured
  evidence — parsing, graph traversal, and arithmetic, not a model's guess.
  Determinism is the whole basis for trusting a tool that tells a regulated
  industry "your lineage has a gap."
- **Never panics.** Binary files, truncated files, invalid UTF-8, 50MB
  single-line files — a broken file produces a diagnostic and a partial
  report, not a crash you can't get a repro for.
- **Every finding is traceable.** File, line, column. "Trust me" isn't an
  acceptable output in a regulated context.
- **One binary, no installer.** Copy it to the desktop and run it — see
  [Install](#install).

The full reasoning, and what it costs, is in [`docs/CONSTRAINTS.md`](docs/CONSTRAINTS.md).

## Install

**Build from source** (works today):

```bash
git clone https://github.com/hrach-gevorgyan/klew.git
cd klew
cargo build --release -p klew-cli
# binary at target/release/klew (or klew.exe on Windows)
```

Requires Rust 1.83 or later. No other dependencies — the whole workspace
builds with `cargo build`, nothing to configure first.

**Prebuilt binaries** are not published while Klew is a draft.
[`.github/workflows/release.yml`](.github/workflows/release.yml) builds them
for Windows, Linux, and macOS once a version is tagged.

## Quick start

```bash
klew audit path/to/study
```

Writes three files into the current directory (`--output-dir` to choose
another):

- `audit.html` — the report. Open it in a browser, offline, no server
  needed. Read-only, on purpose.
- `audit.xlsx` — the worksheet you actually review from. One row per
  finding, a Status dropdown (Open / In review / Closed, closing requires a
  reason), plus a Rules coverage sheet and a study summary — the way a P21
  issue tracker works: a shared file on a network drive, one editor at a
  time, Excel's own file lock doing the coordination.
- `audit.json` — the same data, for anything else that wants to read it.

Review happens in the worksheet. Re-running `klew audit` on the same study
finds the newest workbook in the output folder automatically and carries its
decisions forward — closed stays closed, in review stays in review — so
review work is never repeated.

```bash
klew impact ADAM.ADSL          # what has to run to produce this, and what reads it
klew graph path/to/study       # a Mermaid diagram of the whole lineage graph
```

Run `klew --help`, `klew audit --help`, or `klew graph --help` for the full
option list — logs directories, `--no-snippets` for reports that travel under
looser controls than the code they describe, fixing the clock for
reproducible runs, and how to tell Klew a study's folder layout instead of
letting it guess.

## Project status

Phases 0 through 7 — lexer, parser, lineage graph, metrics, all 42 findings
rules, and the report itself — are implemented: 640+ tests across the workspace,
fuzz targets on both the lexer and the parser, clippy clean, zero panics on
any code path that touches parsed input. Phase 8 (packaging for a v1.0
release) is in progress. The full gated plan, with what "done" means for each
phase, is in [`docs/ROADMAP.md`](docs/ROADMAP.md).

## Documentation

| Doc | Covers |
|---|---|
| [`docs/CONSTRAINTS.md`](docs/CONSTRAINTS.md) | The environment this has to run in, and why each hard rule exists |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Crate layout, data flow, dependency direction |
| [`docs/DATA-MODEL.md`](docs/DATA-MODEL.md) | The types: entities, edges, findings, `AuditResult` |
| [`docs/SAS-PARSING.md`](docs/SAS-PARSING.md) | How the two-pass parser works, and why there's no full AST |
| [`docs/RULES-CATALOG.md`](docs/RULES-CATALOG.md) | Every finding rule, what it catches, and its near-miss |
| [`docs/TESTING.md`](docs/TESTING.md) | The test strategy — snapshots, property tests, fuzzing, golden graphs |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Design decisions in the order they were made, including the ones later reversed |
| [`docs/GLOSSARY.md`](docs/GLOSSARY.md) | User-facing terms, defined once |
| [`docs/RELEASING.md`](docs/RELEASING.md) | How a version gets from this repo onto someone else's machine — the checklist, the tag, what triggers what |

Want to contribute? Start with [`CONTRIBUTING.md`](CONTRIBUTING.md).

## License

Free to use, not to sell: see [LICENSE](LICENSE).
