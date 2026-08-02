/* select ... into : builds macro variables, including lists that later become
   dataset names. The macro variables are real entities; the datasets they
   later name are not knowable. */

proc sql noprint;

   select distinct paramcd
     into :paramlist separated by " "
     from adam.adlb;

   select count(*)
     into :n_param trimmed
     from (select distinct paramcd from adam.adlb);

   select usubjid, trt01p
     into :subj1 - :subj10,
          :trt1  - :trt10
     from adam.adsl
    where saffl = "Y";

quit;

%macro loop_params;
   %local i p;
   %do i = 1 %to %sysfunc(countw(&paramlist));
      %let p = %scan(&paramlist, &i);
      data work.param_&p;
         set adam.adlb;
         where paramcd = "&p";
      run;
   %end;
%mend loop_params;

%loop_params;
