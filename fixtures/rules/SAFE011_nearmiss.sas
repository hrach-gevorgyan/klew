/* NEAR-MISS — IN= on every contributor and an explicit decision about which
   combinations to keep. This is the shape the rule is asking for. */
data work.combined;
   merge sdtm.dm(in=indm) sdtm.ex(in=inex);
   by usubjid;
   if indm;
run;
