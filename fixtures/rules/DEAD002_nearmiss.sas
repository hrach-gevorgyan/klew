/* NEAR-MISS — everything produced here is consumed here. */
data work.intermediate;
   set sdtm.dm;
run;

data work.final;
   set work.intermediate;
run;

proc print data=work.final;
run;
