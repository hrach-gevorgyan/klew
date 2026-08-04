# RUN003 near-miss

Two files here match no program, and neither is an orphan:

- `output/t_14_2_1_demog.rtf` — an output is named for the table it holds,
  never for the program that built it.
- `output/t_14_3_1_ae.lst` — a table listing is named the same way. This one
  is the case that broke the rule's first draft, which reported every `.lst`
  whose stem matched no program and so fired on every table in the study.
  A QC listing *is* named for its program and a table listing is not, and the
  two are indistinguishable from the file name — so RUN003 reads logs only,
  where the naming convention is the one SAS itself enforces.
