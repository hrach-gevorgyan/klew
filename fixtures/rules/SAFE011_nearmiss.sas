/* NEAR-MISS — the flag is on the side whose absence means something, and the
   other side does not need one. This is how the pattern is normally written on
   purpose, and it is the case the rule used to report: a study is mostly made
   of merges like this, so firing here made SAFE011 noise. */
data work.combined;
   merge sdtm.dm(in=indm) sdtm.ex;
   by usubjid;
   if indm;
run;
