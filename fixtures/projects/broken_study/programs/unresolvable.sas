/*----------------------------------------------------------------------
  Nothing here can be resolved statically. Every dataset name is computed
  at runtime — this is the fixture that must yield Unresolvable with the
  correct reason, not a guessed name.
  ----------------------------------------------------------------------*/

data _null_;
   set control.runlist;
   call symputx("target", strip(dataset_name));
   call symputx("srclib", strip(library_name));
run;

%let stamp = %sysfunc(putn(%sysfunc(today()), yymmddn8.));

%macro pick(mode=);
   %if &mode = FULL %then %let source = sdtm.ae;
   %else %let source = work.ae_subset;

   data &srclib..&target._&stamp;
      set &source;
   run;
%mend pick;

%pick(mode=FULL);

data out_&undefined_var;
   set &&ds&i;
run;
