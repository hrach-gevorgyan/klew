/* NEAR-MISS — the same dataset sorted twice by DIFFERENT keys, which is not
   redundant and is how a program prepares one dataset for two merges. The
   out= sort is a copy, not an in-place re-sort, so it is not one either. */
proc sort data=sdtm.ae;
   by usubjid aestdtc;
run;

proc sort data=sdtm.ae;
   by aedecod usubjid;
run;

proc sort data=sdtm.ae out=work.by_site;
   by siteid;
run;
