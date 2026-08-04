/* SAFE011 — merged on a key and nobody asked which side a record came from.
   Neither contributor carries IN=, so a subject present in only one of them
   still produces a row, with the other side's variables missing and nothing
   in the step saying whether that was intended. */
data work.combined;
   merge sdtm.dm sdtm.ex;
   by usubjid;
run;
