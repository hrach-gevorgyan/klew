/* DEAD003 — assigned and never referenced. */
%let unused_cutoff = 2024-01-31;

data work.x;
   set sdtm.dm;
run;
