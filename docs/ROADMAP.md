# Roadmap

Klew is a **draft**. It reads SAS, builds the lineage, runs 42 checks and writes the
report. What is missing is proof on real work.

## Before 1.0

Version 1.0 waits for all of these:

- [ ] **A real study.** Somebody allowed to, on a machine allowed to hold it, runs
      Klew and gets a report they would show a colleague without apologising.
- [ ] **Somebody else.** A person who is not the author uses it without help.
- [ ] **Something new.** It tells them at least one true thing they did not know.
- [ ] **Real SAS.** The bundled test programs run in a SAS session, and what SAS did
      matches what Klew said.
- [ ] **No crashes** on anything it has been given.

Real code never comes into this repository. Only what was learned from it does.

## Next

- **More procedures.** `LIFETEST`, `PHREG`, `SGPLOT` and `COPY` are recognised by
  name, but their options are not all understood yet, and Klew says so in its notes.
- **How much a QC program covers.** Today a check of one parameter counts the same as
  a check of everything.
- **Output names kept outside the code**, for teams whose table names come from a
  spreadsheet.

## Later, maybe

- Following single variables, not only datasets
- Several studies in one report
- R

## Not planned

- Any use of the network
- AI in the analysis
- Running SAS, or expanding macros
- Changing your code for you

The reasons are in [CONSTRAINTS.md](CONSTRAINTS.md) and [DECISIONS.md](DECISIONS.md).
