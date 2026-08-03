/* NEAR-MISS — an unknown PROC and an implicit step terminator are both normal
   SAS. They produce diagnostics, but they say nothing about whether Klew read
   the file, so RISK005 must not fire on them. */
data work.first;
   set sdtm.dm;

proc lifetest data=work.first;
   time aval * cnsr(1);
run;
