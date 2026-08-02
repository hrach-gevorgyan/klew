/* A step with no data= uses _LAST_, the most recently created dataset. The
   reference is real but written nowhere — resolving it means tracking creation
   order, and getting it wrong points the edge at the wrong dataset without any
   visible sign. */

data work.step_one;
   set sdtm.dm;
run;

proc sort;                 /* sorts WORK.STEP_ONE */
   by usubjid;
run;

proc print;                /* prints WORK.STEP_ONE */
   var usubjid age;
run;

data work.step_two;
   set sdtm.ae;
run;

proc freq;                 /* now WORK.STEP_TWO, not STEP_ONE */
   tables aesev;
run;

proc means data=_last_ noprint;
   var aesevn;
   output out=work.last_stats mean=mean;
run;
