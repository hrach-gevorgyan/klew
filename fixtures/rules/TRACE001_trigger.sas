/* TRACE001 — the dataset name comes from data, so lineage through it cannot
   be verified. This is the finding the product exists for. */
data _null_;
   set control.registry;
   call symputx("target", strip(dsname));
run;

data work.out;
   set &target;
run;
