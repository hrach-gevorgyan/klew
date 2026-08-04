/* Builds the adverse-event analysis dataset. */
data adam.adae;
   merge sdtm.ae(in=inae) adam.adsl(keep=usubjid trt01p);
   by usubjid;
   if inae;
run;
