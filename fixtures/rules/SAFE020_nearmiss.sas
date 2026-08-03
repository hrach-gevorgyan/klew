/* NEAR-MISS — every step names its input. Ordinary code, and the shape the
   rule is asking for. */
data work.first;
   set sdtm.dm;
run;

data work.second;
   set work.first;
   keep USUBJID;
run;
