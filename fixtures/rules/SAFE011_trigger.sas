/* SAFE011 — merged on a key, but only one side carries IN=. A subject in
   SDTM.EX and not in SDTM.DM still produces a row, with the demography
   variables missing and nothing saying so. */
data work.combined;
   merge sdtm.dm(in=a) sdtm.ex;
   by usubjid;
run;
