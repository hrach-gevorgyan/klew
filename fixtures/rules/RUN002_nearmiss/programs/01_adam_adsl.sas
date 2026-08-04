/* Builds the subject-level dataset. An ordinary production program:
   it runs steps, so a submitted run leaves a log. */
data adam.adsl;
   set sdtm.dm;
   length TRT01P $40;
   TRT01P = arm;
run;

proc sort data=adam.adsl;
   by usubjid;
run;
