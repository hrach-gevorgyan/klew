/* The value depends on a branch taken at runtime. Klew must not pick one and
   present it as fact — both branches are visible, neither is the answer. */

%let mode = ;

%macro choose;
   %if &mode = FULL %then %let source = sdtm.ae;
   %else %if &mode = SUBSET %then %let source = work.ae_subset;
   %else %let source = work.ae_empty;

   data work.chosen;
      set &source;
   run;
%mend choose;

%choose;
