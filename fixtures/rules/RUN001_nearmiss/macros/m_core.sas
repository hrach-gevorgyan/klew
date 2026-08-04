/* A macro library. Every step sits inside a %macro, so submitting the
   file runs nothing and there is no log for it to leave. */
%macro sortu(data=, out=, by=);
   proc sort data=&data out=&out nodupkey;
      by &by;
   run;
%mend sortu;

%macro nobs(ds=, out=n);
   proc sql noprint;
      select count(*) into :&out trimmed from &ds;
   quit;
%mend nobs;
