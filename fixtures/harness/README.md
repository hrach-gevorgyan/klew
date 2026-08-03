# Fixture execution harness

Runs the fixture corpus through a real SAS session and checks the logs.

**Status: never executed.** There is no SAS in this project's development
environment, so this harness is written and its log checker is tested, but no
fixture has been run through SAS. That gap is the point of the exercise, and
it is not closed until someone runs this and reports back.

Klew does not analyse this directory — it sits outside every project, so
nothing here appears in an audit.

## What is here

| File | |
|---|---|
| `make_inputs.sas` | Synthetic `RAW.DEMOG` and `RAW.AELOG`. 24 subjects, 31 AEs, every value invented. |
| `run_project.sas` | Executes one project. Creates the directories the fixtures name. |
| `check_logs.mjs` | Reads the logs and decides whether the run worked. Node, no dependencies. |
| `MANIFEST.md` | Which projects are meant to run, and which are meant to fail. |

## Running it

Two projects are supported today: `simple_study` and `clean_study`.

```bash
mkdir -p out
KLEW_REPO=$(pwd) KLEW_PROJECT=simple_study \
  sas -sysin fixtures/harness/run_project.sas \
      -log out/simple_study.log -print out/simple_study.lst
```

`clean_study` needs a study root as well, because `config/study_setup.sas`
reads `STUDY_ROOT` from the environment and aborts without it:

```bash
STUDY_ROOT=$(pwd)/out/clean KLEW_REPO=$(pwd) KLEW_PROJECT=clean_study \
  sas -sysin fixtures/harness/run_project.sas \
      -log out/clean_study.log -print out/clean_study.lst
```

Then read the verdict:

```bash
node fixtures/harness/check_logs.mjs out/*.log
```

## Why the log and not the exit code

A SAS session exits 0 after a step fails often enough that the exit code
proves nothing. `check_logs.mjs` treats four NOTEs as failures, not warnings,
because in clinical code they are how a dataset silently comes out wrong:

- an implicit numeric-to-character conversion
- a variable read before it is set
- a MERGE with repeats of BY values on both sides
- a step that stopped because of errors

It has a self-test, which is how it was developed without SAS:

```bash
node fixtures/harness/check_logs.mjs --self-test
```

## The one thing this harness must never do

It must not edit a fixture to make it run. `simple_study` names
`/data/study/raw` literally, and that hardcoded path is exactly what HARD001
fires on — parameterising it away would delete the finding the fixture exists
to produce. So the harness creates the directory instead.

On Windows `/data/study/raw` resolves against the current drive and is
created without special rights. On Unix it needs a writable `/data`, which is
the one place this may need a hand:

```bash
sudo install -d -o "$USER" /data
```

## What running it is for

Not "does it compile". The question is whether the lineage Klew reports
matches what SAS actually does. Once the logs are clean, reconcile the real
lineage against `fixtures/*/expected.toml` and the Phase 4 golden graphs. Any
disagreement is a bug in one of them, and finding out which is the whole
reason for running the corpus.
