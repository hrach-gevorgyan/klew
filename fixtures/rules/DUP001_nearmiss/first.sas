/* NEAR-MISS — two programs sharing a header and a short idiom. Comments are
   stripped before hashing, and the shared code is far under the threshold, so
   neither forms a clone group. */
/*----------------------------------------------------------------------------
  Study   : ABC-001
  Purpose : Something.
  ----------------------------------------------------------------------------*/
data work.first;
   set sdtm.dm;
   usubjid = catx("-", studyid, siteid, subjid);
run;
