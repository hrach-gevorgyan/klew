/* The name comes from data. Nothing static can know it — this is the case
   TRACE001 exists to report. */

data _null_;
   set control.dataset_registry;
   where active = "Y";
   call symput("target", strip(dsname));
   call symputx("targetlib", strip(libref));
run;

data &targetlib..&target;
   set sdtm.dm;
run;

proc print data=&target;
run;
