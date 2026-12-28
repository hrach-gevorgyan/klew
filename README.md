<p align="center">
  <img src="docs/images/banner.svg" alt="Klew. Follow any number back to where it came from." width="100%">
</p>

<h3 align="center">Your data gets validated. Who validates the code?</h3>

<p align="center">
  Klew reads a folder of clinical SAS programs and shows you what is risky,<br>
  where every result came from, and what to run again when something changes.
</p>

<p align="center">
  <a href="https://github.com/hrach-gevorgyan/klew/actions/workflows/ci.yml"><img src="https://github.com/hrach-gevorgyan/klew/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/status-draft-e8a33d" alt="Status: draft">
  <img src="https://img.shields.io/badge/network-never-2dd4bf" alt="Network: never">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-free_to_use%2C_not_to_sell-56565c" alt="License: free to use, not to sell"></a>
</p>

<p align="center">
  <a href="#try-it"><b>Try it</b></a> ·
  <a href="#what-it-catches">What it catches</a> ·
  <a href="#built-for-locked-down-rooms">Security</a> ·
  <a href="#before-you-trust-it">Limits</a> ·
  <a href="#license">License</a>
</p>

<br>

```console
$ klew audit my_study

102 programs read, 58 datasets in libraries, 124 in WORK
38 things to fix
     7 Critical
     8 High
    12 Medium
     9 Low
     2 Info
```

One command, one HTML file. Open it anywhere, with the network cable pulled out.

<br>

## Follow the thread

Raw data to SDTM to ADaM to every table, drawn from the code itself. Pick any
result and walk it back, one program at a time.

<img src="docs/images/pipeline.png" alt="Raw, SDTM, ADaM and result datasets joined by the programs that build them" width="100%">

**The medication data changed. What do we re-run?**

```console
$ klew impact my_study SDTM.CM

3 program(s) to re-run, 5 dataset(s) rebuilt, 1 deliverable(s) affected
```

<br>

## See the problem, not a rule number

Every finding shows the line, says what goes wrong, and tells you what to do
about it.

<img src="docs/images/finding.png" alt="A MERGE without a BY statement, with the code and the fix" width="100%">

<br>

## Find out if your QC is real

Who checked what, whether the comparison could ever have failed, and whether the
QC program is just a copy of the code it checks.

<img src="docs/images/qc.png" alt="Each ADaM dataset, what built it, what checked it, and whether the comparison was fair" width="100%">

<br>

## What it catches

42 checks, worst first. A few that ruin a database lock:

| | |
|---|---|
| 🔴 | Two programs write the same dataset, and whichever ran last wins |
| 🔴 | One subject's `USUBJID` is hardcoded in a program |
| 🔴 | An output the code names is missing, or 0 KB |
| 🔴 | The log is switched off, so nothing proves the run was clean |
| 🟠 | A `MERGE` has no `BY` |
| 🟠 | A `PROC COMPARE` could pass even though the data differ |
| 🟠 | The QC program was copied from production |
| 🟡 | One format name, two different sets of values |

[See all 42](docs/RULES-CATALOG.md), including what each one deliberately ignores.

<br>

## Try it

**Ready-made:** download the file for Windows, Linux or macOS from
[Releases](https://github.com/hrach-gevorgyan/klew/releases), unpack it, and run
`klew audit my_study`.

**From source,** with [Rust](https://rustup.rs) 1.89 or later. A whole made-up Phase
III study is included, so there is something to look at in two minutes.

```bash
git clone https://github.com/hrach-gevorgyan/klew.git
cd klew
cargo run --release -p klew-cli -- audit fixtures/projects/tuv001_study \
  --logs fixtures/projects/tuv001_study/output/logs --output-dir klew-report
```

Open `klew-report/audit.html`. Beside it is `audit.xlsx`, for reviewing: close a
finding there with a reason, and the next run remembers.

<details>
<summary><b>More commands and options</b></summary>
<br>

```bash
klew audit  my_study --logs my_study/logs   # read the run logs too
klew audit  my_study --no-snippets          # leave source code out of the report
klew impact my_study ADAM.ADSL              # what to re-run if ADSL changes
klew graph  my_study                        # the dependency graph, as Mermaid
```

`cargo build --release -p klew-cli` gives you one file, `target/release/klew`, to
copy wherever you like.

Klew needs no configuration. To name your folders, change a threshold or switch a
rule off, copy [`klew.toml.example`](klew.toml.example) into the study as
`klew.toml`.

</details>

<br>

## Built for locked-down rooms

- **It cannot phone home.** No telemetry, no updates, no uploads. The build fails
  if a networking library ever gets in.
- **It never touches your study.** Klew only reads. It does not run SAS.
- **No AI.** The same code gives the same answer, and every answer has a line
  number.
- **Nothing to install.** One 5 MB file, no admin rights.
- **It admits what it cannot see.** SAS macros can hide a dataset name until run
  time. Klew marks the gap instead of guessing.
- **It does not make you wait.** 1,000 programs in about a second on an ordinary
  development PC.

<br>

## Before you trust it

Klew is a **draft**. Know its limits:

- It has never been used on a live study. The bundled studies are made up and have
  not been run in real SAS. Do not use it as validation evidence.
- `klew impact` would rather list one program too many than miss one.
- "Checked" means somebody compares the dataset, not that every row and parameter
  is covered.
- It follows datasets, not single variables, and reads only SAS.

<br>

## Read more

[Every check](docs/RULES-CATALOG.md) ·
[The report](docs/REPORT.md) ·
[The sample study](fixtures/projects/tuv001_study/README.md) ·
[JSON format](docs/DATA-MODEL.md) ·
[How it works](docs/ARCHITECTURE.md) ·
[Roadmap](docs/ROADMAP.md) ·
[All documents](docs/README.md)

**Found something it gets wrong?** That is the best thing you can send. A few
lines of made-up SAS are enough, and never real study code:
[open an issue](https://github.com/hrach-gevorgyan/klew/issues/new/choose) or read
[how to contribute](CONTRIBUTING.md). Questions go [here](SUPPORT.md), security
problems [here](SECURITY.md).

## License

**Free to use, including at work. Not free to sell.**

You may use, copy and change Klew. Keep the author's name on it, and on its
reports. To sell Klew, or something built on it,
[ask for a paid license](https://github.com/hrach-gevorgyan/klew/issues/new/choose).
The [LICENSE](LICENSE) has the exact terms.

<p align="center">
  <br>
  <sub>A <i>clew</i> is the ball of thread that led Theseus out of the labyrinth. It is where the word <i>clue</i> comes from.</sub>
  <br><br>
  Klew © 2026 <a href="https://github.com/hrach-gevorgyan"><b>Hrach Gevorgyan</b></a>
</p>
