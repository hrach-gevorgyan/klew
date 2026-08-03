/* NEAR-MISS — two reads, which is ordinary: a summary pass and a detail pass
   answer different questions and cannot come from one table. The threshold is
   three for exactly this reason. */
data work.summary;
   set adam.adae;
run;

data work.detail;
   set adam.adae;
run;
