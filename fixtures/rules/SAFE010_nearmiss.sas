/* NEAR-MISS — the same merge done properly, with BY and both sides sorted
   first. Ordinary code; the rule must be silent.

   The word `merge` also appears as a variable name below, which must not be
   read as a MERGE statement. */
proc sort data=sdtm.dm; by usubjid; run;
proc sort data=sdtm.ex; by usubjid; run;

data work.combined;
   merge sdtm.dm(in=a) sdtm.ex(in=b);
   by usubjid;
   if a and b;
   merge_note = "joined on usubjid";
run;
