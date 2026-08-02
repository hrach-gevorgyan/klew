/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 04_adam_adsl.sas
  Purpose  : Subject-level analysis dataset.
  Input    : SDTM.DM
  Output   : ADAM.ADSL
  ----------------------------------------------------------------------*/

data adam.adsl;
   set sdtm.dm;

   length trt01p $ 40 trt01pn 8 saffl $ 1 ittfl $ 1 agegr1 $ 10;

   trt01p = arm;
   if armcd = "PBO" then trt01pn = 0;
   else if armcd = "DRUGX" then trt01pn = 1;
   else trt01pn = .;

   if rfstdtc ne " " then saffl = "Y";
   else saffl = "N";

   if armcd in ("PBO", "DRUGX") then ittfl = "Y";
   else ittfl = "N";

   if age = . then agegr1 = "Missing";
   else if age < 65 then agegr1 = "<65";
   else agegr1 = ">=65";
run;

proc sort data=adam.adsl;
   by usubjid;
run;
