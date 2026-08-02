/* Steps that only exist if a condition holds at run time. Both branches are
   visible; only one executes. Reporting both is right — reporting one as fact
   is not, and reporting neither loses the lineage entirely. */

%macro conditional_build(period=);

   %if %sysfunc(exist(adam.adsl)) %then %do;
      data work.from_adsl;
         set adam.adsl;
      run;
   %end;
   %else %do;
      data work.from_adsl;
         set sdtm.dm;
      run;
   %end;

   %if &period = INTERIM %then %do;
      data work.analysis_set;
         set work.from_adsl;
         where trtsdt <= "&cutoff"d;
      run;
   %end;
   %else %if &period = FINAL %then %do;
      data work.analysis_set;
         set work.from_adsl;
      run;
   %end;

   %if %symexist(extra_source) %then %do;
      proc append base=work.analysis_set data=&extra_source;
      run;
   %end;

%mend conditional_build;

%conditional_build(period=FINAL);
