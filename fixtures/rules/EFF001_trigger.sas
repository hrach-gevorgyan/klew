/* EFF001 — sorted, then sorted again by the same keys with nothing changed
   in between. The second sort does no work. */
proc sort data=sdtm.ae;
   by usubjid aestdtc;
run;

proc sort data=sdtm.ae;
   by usubjid aestdtc;
run;
