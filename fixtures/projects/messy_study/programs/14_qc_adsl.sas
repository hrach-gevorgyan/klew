/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 14_qc_adsl.sas
  Purpose  : Independent QC re-derivation of ADSL, compared against
             production. The QC copy is built from SDTM only - it must
             not read ADAM.ADSL, and the graph should show that.
  ----------------------------------------------------------------------*/

%include "macros/mstd_setup.sas";

data qc.adsl;
   set sdtm.dm;

   length trt01p $ 40 saffl $ 1 agegr1 $ 10;

   trt01p = arm;
   if armcd = "PBO" then trt01pn = 0;
   else if armcd = "DRUGX" then trt01pn = 1;
   else trt01pn = .;

   if rfstdtc ne " " then saffl = "Y";
   else saffl = "N";

   if age = . then agegr1 = "Missing";
   else if age < 18 then agegr1 = "<18";
   else if age < 65 then agegr1 = "18-64";
   else agegr1 = ">=65";
run;

proc sort data=qc.adsl;
   by usubjid;
run;

proc compare base=adam.adsl compare=qc.adsl
             out=qc.adsl_diff outnoequal listall
             maxprint=(50, 100);
   id usubjid;
   var trt01p trt01pn saffl agegr1;
run;
