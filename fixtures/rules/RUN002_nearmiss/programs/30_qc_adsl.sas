/* Independent QC of ADSL. PROC COMPARE prints what differed to the
   listing, which is where the evidence that this passed actually lives. */
data qc.adsl;
   set sdtm.dm;
   length TRT01P $40;
   TRT01P = arm;
run;

proc sort data=qc.adsl;
   by usubjid;
run;

proc compare base=adam.adsl compare=qc.adsl listall;
   id usubjid;
run;
