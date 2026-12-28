# Klew

**Pinnacle 21 checks your data. Klew checks your code.**

Klew reads a folder of clinical SAS programs and tells you what no data check
can: which two programs write the same dataset, which table cannot be traced
back to raw data, which QC program was copied from the code it is meant to
check, and what has to run again when a dataset changes.

One command. One offline HTML report. No SAS session, no network, no AI.
Free to use, including at work.

```bash
klew audit path/to/study
```

![The Klew worklist: every check that ran, worst first](docs/images/issues.png)

> **Draft — not a finished release.** Klew has been built against the
> made-up studies in [`fixtures/`](fixtures), which have never been executed in a
> real SAS session, and tried on some old public PHUSE code. Never on a live
> study. Rules, output and the JSON format
> can still change. Do not use it as validation evidence. See
> [Known limitations](#known-limitations).

---

## The problem

A study ends with a hundred programs, a macro library nobody fully remembers,
three "temporary" patches, and one person who knows the run order. Then
somebody asks:

- *Where did this number come from?*
- *ADSL changed. What do we re-run?*
- *Was ADTTE really double-programmed, or was the QC copied?*
- *Why does this only work on one laptop?*

The answers are in the code, spread across every file. SAS makes them hard to
see: its macro layer means the text on disk is not the code that runs.

A *clew* is the ball of thread Ariadne gave Theseus to find his way back out of
the labyrinth. It is where the word *clue* comes from.

## What you get

| Question | Where Klew answers it |
|---|---|
| What should I fix first? | **Issues & fixes** — 42 checks, worst first, each with file, line, code and a remedy |
| Where did this result come from? | **Traceability** — every output, step by step, back to raw data |
| What breaks if this changes? | **Traceability** — programs to re-run and results that could move |
| Can somebody else maintain this? | **Codebase health** — complexity, comments, duplicated code |
| What is actually in here? | **Inventory** — programs, macros and their arguments, formats, libraries |
| Did it run, and can we show it? | **Execution & evidence** — run order, QC coverage, logs, missing or empty outputs |

![Raw data to SDTM to ADaM to results, drawn from the code](docs/images/pipeline.png)

### A few of the 42 checks

| Severity | Klew tells you when… |
|---|---|
| Critical | two programs create the same dataset, so whichever ran last wins |
| Critical | a `USUBJID` is hardcoded in a program |
| Critical | the log is suppressed, or an output the code names is missing or 0 KB |
| High | a `MERGE` has no `BY`, or a SQL join has no condition |
| High | a `PROC COMPARE` is narrowed until it could pass whether or not the data agree |
| High | a QC program is a copy of the production program |
| Medium | the same format name is defined twice with different values |

The full list, with what each rule deliberately does *not* flag, is in the
[rules catalog](docs/RULES-CATALOG.md).

### It says what it does not know

Klew does not expand macros and does not guess. Every reference is marked
literal, resolved, partially resolved or unresolvable, and what it could not
follow is listed in the report. A lineage chart that looks complete and is not
is worse than one with a visible gap.

## Try it in two minutes

You need [Rust](https://rustup.rs) 1.89 or later. The repo includes a complete
made-up Phase III oncology study to run it on.

```bash
git clone https://github.com/hrach-gevorgyan/klew.git
cd klew
cargo run --release -p klew-cli -- audit fixtures/projects/tuv001_study \
  --logs fixtures/projects/tuv001_study/output/logs \
  --output-dir klew-report
```

```text
102 programs read, 58 datasets in libraries, 124 in WORK
38 things to fix
     7 Critical
     8 High
    12 Medium
     9 Low
     2 Info
```

Then open `klew-report/audit.html`.

To keep the binary, run `cargo build --release -p klew-cli`. It is one file of
about 5 MB, `target/release/klew` (`klew.exe` on Windows), with nothing to
install beside it. Once a version is released, ready-made files for Windows,
Linux and macOS are on the [Releases page](https://github.com/hrach-gevorgyan/klew/releases).

## Using it on a study

```bash
klew audit  path/to/study                  # the report
klew audit  path/to/study --logs path/to/logs
klew impact path/to/study ADAM.ADSL        # what to re-run if ADSL changes
klew graph  path/to/study                  # the dependency graph, as Mermaid
```

`klew audit` writes three files:

| File | For |
|---|---|
| `audit.html` | Reading. Self-contained, works offline from a shared drive |
| `audit.xlsx` | Reviewing. One row per finding, with a status, reason, name and date |
| `audit.json` | Anything else. A versioned format you can build on |

**Reviewing.** Set findings to *In review* or *Closed* in the workbook; closing
needs a reason. Run Klew again into the same folder and your decisions carry
forward. Closed findings stay visible, marked closed. They only leave the count.

**Sharing.** The report contains your source code. Use `--no-snippets` to leave
it out when the report travels further than the programs may.

**Configuring.** Klew works without configuration. To declare your folder
layout, change thresholds or switch a rule off, copy
[`klew.toml.example`](klew.toml.example) into the study as `klew.toml`. The
settings used are recorded in every report.

## Built for locked-down environments

| | |
|---|---|
| **No network** | No telemetry, update checks or uploads. CI fails if a networking crate enters the dependency tree |
| **No AI** | Parsing, graph traversal and arithmetic. The same code gives the same findings |
| **No installer** | One binary, no admin rights, no runtime |
| **Your code is only read** | Klew never edits a program and never runs SAS |
| **Broken files are expected** | Invalid UTF-8, unclosed quotes and binary files give a note and a partial report, not a crash |
| **Everything is checkable** | Every finding has a file and a line |

It is quick: about 0.1 seconds for the 102-program sample study and just over a
second for 1,000 programs, on one development PC.

## Known limitations

Read these before trusting an answer.

- **Never proven on a live study.** The test studies are made up, and their
  expected results were written by reading the SAS, not by running it.
- **`klew impact` errs towards too many.** Where Klew cannot rule out that a
  temporary dataset came from another program, it keeps the link.
- **QC coverage means "somebody compares it", not "all of it".** A check that
  covers one parameter, or some of the rows, still counts as a check.
- **Datasets, not variables.** Klew cannot tell you which columns feed which.
- **Macros are not expanded.** Dataset names built at run time are reported as
  gaps.
- **SAS only.** No R or Python.

## Documentation

| Read | To find out |
|---|---|
| [Rules catalog](docs/RULES-CATALOG.md) | What each check looks for, and why |
| [The report](docs/REPORT-PLAN.md) | What each screen shows and where it comes from |
| [Data model](docs/DATA-MODEL.md) | How to read `audit.json` |
| [Constraints](docs/CONSTRAINTS.md) | Why there is no network, no AI and no installer |
| [Architecture](docs/ARCHITECTURE.md) | How the code is organised |
| [SAS parsing](docs/SAS-PARSING.md) | How Klew reads SAS without running it |
| [Testing](docs/TESTING.md) · [Fixtures](docs/FIXTURES.md) | How it is tested, and on what |
| [Roadmap](docs/ROADMAP.md) | What is finished and what stands before 1.0 |
| [Decisions](docs/DECISIONS.md) | What was chosen, reversed, and why |
| [Glossary](docs/GLOSSARY.md) · [Releasing](docs/RELEASING.md) | Terms; how a version ships |
| [Changelog](CHANGELOG.md) · [Security](SECURITY.md) | What changed; how to report a problem privately |
| [Getting help](SUPPORT.md) · [Code of conduct](CODE_OF_CONDUCT.md) | Where to ask; how to behave |

## Contributing

The most useful thing you can send is a small, made-up SAS example that Klew
reads wrongly. **Never attach real study code or data.** Start with
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

**Klew © 2026 [Hrach Gevorgyan](https://github.com/hrach-gevorgyan).** Free to
use, not to sell.

| You may | You may not, without a paid agreement |
|---|---|
| Use it for free, at home or at a company, on your own studies | Sell Klew, or a modified version of it |
| Read, copy and change the code | Sell a product or hosted service built on it |
| Share it, with the author's name and license kept | Charge others for a service that is mostly Klew |

The author's name must stay visible in every copy, in anything built from Klew,
and on the reports it produces. The findings in a report belong to you.

Want to sell something based on Klew? [Open a "Paid license"
issue](https://github.com/hrach-gevorgyan/klew/issues/new/choose) and say only
that you would like to talk.

The [LICENSE](LICENSE) file is what counts: MIT terms with the Commons Clause and
an attribution condition. That makes Klew *source-available*, not "open source"
in the strict sense.
