%include "macros/mstd_setup.sas";
%include "macros/m_export_rtf.sas";

data work.vs_base;
   set adam.advs;
   where ablfl = "Y";
   keep usubjid paramcd param trt01p aval;
   rename aval = base;
run;

proc sort data=work.vs_base;
   by usubjid paramcd;
run;

data work.vs_post;
   set adam.advs;
   where ablfl ne "Y";
run;

proc sort data=work.vs_post;
   by usubjid paramcd;
run;

data work.vs_shift;
   merge work.vs_post (in=inpost)
         work.vs_base (in=inbase);
   by usubjid paramcd;
   if inpost and inbase;

   chg = aval - base;
   if base ne 0 and base ne . then pchg = 100 * chg / base;
run;

proc means data=work.vs_shift noprint nway;
   class trt01p paramcd;
   var chg pchg;
   output out=work.vs_shift_stats (drop=_type_ _freq_) n=n mean=mean std=std;
run;

%export_rtf(ds=work.vs_shift_stats, file=t_vs_shift, title2=Change from Baseline in Vital Signs);
