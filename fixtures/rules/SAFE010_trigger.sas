/* SAFE010 — a merge with no BY. SAS joins record 1 to record 1 and record 2
   to record 2, which is only right if both inputs are already sorted the same
   way and hold exactly the same subjects. */
data work.combined;
   merge sdtm.dm sdtm.ex;
run;
