/* A %local shadows the global of the same name inside the macro, and the
   global is unchanged after the macro ends. Getting scope wrong here points
   the edge at the wrong dataset entirely — a silently wrong graph, not a
   visible failure. */

%let lib = adam;

%macro inner;
   %local lib;
   %let lib = work;

   data &lib..shadowed;      /* WORK.SHADOWED */
      set sdtm.dm;
   run;
%mend inner;

%macro outer_no_local;
   %let lib = qc;            /* no %local — this overwrites the global */

   data &lib..reassigned;    /* QC.REASSIGNED */
      set sdtm.dm;
   run;
%mend outer_no_local;

%inner;

data &lib..after_inner;      /* still ADAM.AFTER_INNER */
   set sdtm.dm;
run;

%outer_no_local;

data &lib..after_outer;      /* now QC.AFTER_OUTER */
   set sdtm.dm;
run;
