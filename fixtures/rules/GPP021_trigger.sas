/* GPP021 — logging switched off. The run still happens; the evidence that it
   happened, and of what each step did, does not survive it. */
options nonotes nosource;

data adam.adsl;
   set sdtm.dm;
run;
