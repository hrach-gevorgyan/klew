/* NEAR-MISS — written first, then read. The ordinary order, and the rule must
   be silent on it. */
data work.summary;
   set adam.adsl;
   keep USUBJID AGE;
run;

data work.report;
   set work.summary;
   flag = "Y";
run;
