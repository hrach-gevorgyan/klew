/* GPP021 — logging switched off. The run still happens; the evidence that it
   happened, and of what each step did, does not survive it. */
options nonotes nosource;

data adam.adsl;
   set sdtm.dm;
run;

/* And the other way it is done, which is more thorough than any option: the
   log is redirected somewhere nobody keeps. Whatever this run did, there is
   no record of it afterwards. */
proc printto log="/dev/null" new;
run;

data adam.adae;
   set sdtm.ae;
run;
