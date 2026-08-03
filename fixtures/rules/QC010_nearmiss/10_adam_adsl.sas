/* The DEV program, written as a data step. */
data adam.adsl;
   set sdtm.dm;
   length SAFFL ITTFL $1 AGEGR1 $16;
   if AGE >= 18 then AGEGR1 = "18-64";
   else if AGE >= 65 then AGEGR1 = ">=65";
   else AGEGR1 = "<18";
   if TRT01P ne "" then SAFFL = "Y"; else SAFFL = "N";
   if RANDFL = "Y" then ITTFL = "Y"; else ITTFL = "N";
   keep USUBJID AGE AGEGR1 SAFFL ITTFL TRT01P;
run;
