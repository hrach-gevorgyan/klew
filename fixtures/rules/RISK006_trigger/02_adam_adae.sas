/* Reads ADSL, which the driver has not run yet. */
data adam.adae;
   merge sdtm.ae adam.adsl;
   by usubjid;
run;
