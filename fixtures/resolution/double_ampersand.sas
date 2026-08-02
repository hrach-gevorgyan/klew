/* Indirect references. &&ds&i needs two resolution passes and the value of &i
   at the moment of the pass — inside a loop that means a different dataset
   each iteration. Klew does not expand macros, so these are Unresolvable even
   though every underlying value is visible in the file. Reporting them as
   resolved would be a confident lie. */

%let ds1 = sdtm.dm;
%let ds2 = sdtm.ae;
%let ds3 = sdtm.vs;
%let n   = 3;

%macro stack;
   %do i = 1 %to &n;
      data work.copy&i;
         set &&ds&i;
      run;
   %end;

   /* Three levels: &&&outer resolves to the value of the value. */
   %let outer = ds1;
   data work.triple;
      set &&&outer;
   run;
%mend stack;

%stack;
