/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 05_adam_adsl.sas
  Purpose  : Subject-level analysis dataset. Read by nearly everything
             downstream - the highest fan-in dataset in the project.
  ----------------------------------------------------------------------*/

%include "macros/mstd_setup.sas";
%include "macros/m_derive_flags.sas";

proc sql;
   create table work.first_dose as
      select usubjid,
             min(input(aestdtc, yymmdd10.)) as trtsdt format=date9.
        from sdtm.ae
       group by usubjid;
quit;

data work.adsl_pre;
   merge sdtm.dm         (in=indm)
         work.first_dose (in=indose);
   by usubjid;
   if indm;

   length trt01p $ 40 agegr1 $ 10;
   trt01p = arm;
   if armcd = "PBO" then trt01pn = 0;
   else if armcd = "DRUGX" then trt01pn = 1;
   else trt01pn = .;

   if age = . then agegr1 = "Missing";
   else if age < 18 then agegr1 = "<18";
   else if age < 65 then agegr1 = "18-64";
   else agegr1 = ">=65";

   astdt = trtsdt;
run;

%derive_flags(inds=work.adsl_pre, outds=adam.adsl);

proc sort data=adam.adsl;
   by usubjid;
run;
