/* Reading macro variables from inside the data step, and resolving text at
   run time. symget takes the variable NAME from data, so even the identity of
   the macro variable is unknown — a level worse than an unknown value. */

%let target_dm = sdtm.dm;
%let target_ae = sdtm.ae;

data _null_;
   set control.step_list;
   varname = cats("target_", strip(domain));
   dsname  = symget(varname);              /* which macro var? unknowable */
   code    = resolve("&&target_" || strip(domain));
   call symputx("chosen", dsname);
run;

data work.from_symget;
   set &chosen;
run;

%macro from_env;
   %if %symexist(override_lib) %then %do;
      data %superq(override_lib)..out;
         set sdtm.dm;
      run;
   %end;
%mend from_env;

%from_env;
