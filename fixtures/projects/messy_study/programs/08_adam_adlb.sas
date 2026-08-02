%include "macros/mstd_setup.sas";
%include "macros/m_derive_flags.sas";

proc sort data=sdtm.lb out=work.lb_srt;
   by usubjid;
run;

data work.adlb_pre;
   merge work.lb_srt (in=inlb)
         adam.adsl   (in=inadsl keep=usubjid trt01p trt01pn saffl trtsdt);
   by usubjid;
   if inlb and inadsl;

   astdt   = input(lbdtc, yymmdd10.);
   aval    = lbstresn;
   paramcd = lbtestcd;

   /* Hardcoded clinical thresholds - HARD002 territory. */
   if paramcd = "ALT" and aval > 120 then alertfl = "Y";
   else if paramcd = "AST" and aval > 100 then alertfl = "Y";
   else if paramcd = "BILI" and aval > 2.5 then alertfl = "Y";
   else alertfl = "N";
run;

%derive_flags(inds=work.adlb_pre, outds=adam.adlb);

proc sort data=adam.adlb;
   by usubjid paramcd astdt;
run;
