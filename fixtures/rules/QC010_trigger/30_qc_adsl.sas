/* QC010 — this "independent" check began as a copy of the DEV program. The
   derivation logic is the same code with the output renamed, so PROC COMPARE
   passes whatever the logic gets wrong. */
data qc.adsl;
   set sdtm.dm;
   length SAFFL ITTFL $1 AGEGR1 $16;
   if AGE >= 18 then AGEGR1 = "18-64";
   else if AGE >= 65 then AGEGR1 = ">=65";
   else AGEGR1 = "<18";
   if TRT01P ne "" then SAFFL = "Y"; else SAFFL = "N";
   if RANDFL = "Y" then ITTFL = "Y"; else ITTFL = "N";
   keep USUBJID AGE AGEGR1 SAFFL ITTFL TRT01P;
run;

proc compare base=adam.adsl compare=qc.adsl listall;
run;
