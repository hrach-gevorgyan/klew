/* A %macro defined inside another %macro — legal, and the inner definition
   only exists once the outer has been called. The nesting tree must show
   inner inside outer, not two siblings. */

%macro outer(study=);

   %local dsname;
   %let dsname = work.outer_&study;

   %macro inner(suffix=);
      data work.inner_&suffix;
         set sdtm.dm;
      run;
   %mend inner;

   data &dsname;
      set raw.demog;
   run;

   %inner(suffix=a);
   %inner(suffix=b);

%mend outer;

%outer(study=abc001);
