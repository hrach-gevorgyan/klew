/* A data step closed by the next step rather than by run;. Extremely common
   in real code and not an error — SAS terminates the open step implicitly. */

data work.vs_clean;
   set sdtm.vs;
   where vstestcd in ("SYSBP", "DIABP", "PULSE");

data work.vs_baseline;
   set work.vs_clean;
   if vsblfl = "Y";

proc sort data=work.vs_baseline out=work.vs_sorted;
   by usubjid vstestcd;

data work.vs_final;
   set work.vs_sorted;
run;
