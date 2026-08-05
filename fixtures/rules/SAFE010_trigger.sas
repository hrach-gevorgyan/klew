/* SAFE010 — a merge with no BY. SAS joins record 1 to record 1 and record 2
   to record 2, which is only right if both inputs are already sorted the same
   way and hold exactly the same subjects. */
data work.combined;
   merge sdtm.dm sdtm.ex;
run;

/* And the SQL form of the same mistake, which is how most joins in a study
   written this decade are spelled. Nothing relates the two tables, so every
   row of one is paired with every row of the other. */
proc sql;
   create table work.everything as
   select a.usubjid, b.aeterm
   from sdtm.dm as a, sdtm.ae as b;
quit;
