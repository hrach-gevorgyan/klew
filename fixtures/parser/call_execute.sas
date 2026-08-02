/* call execute builds SAS code from data and runs it after the step. The
   generated code is invisible to any static tool — every dataset it touches
   is unknowable. This is the honest-uncertainty case that matters most,
   because the code looks tidy and a naive parser reports zero references. */

data _null_;
   set control.domain_list;
   call execute('data sdtm.' || strip(domain) || ';');
   call execute('   set raw.' || strip(source) || ';');
   call execute('run;');
run;

data _null_;
   set control.domain_list;
   call execute(cats('%build_domain(domain=', domain, ', indata=raw.', source, ');'));
run;

/* dosubl runs code immediately rather than after the step; same problem. */
data _null_;
   rc = dosubl('proc sort data=sdtm.dm out=work.dm_sorted; by usubjid; run;');
run;
