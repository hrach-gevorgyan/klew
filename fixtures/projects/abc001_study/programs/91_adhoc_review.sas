/*---------------------------------------------------------------------------
  91_adhoc_review.sas

  Written for the 12 March safety review meeting. Not in the driver, not
  validated, and nobody has deleted it. This is what accumulates in every
  study folder, and DEAD004 should ask about it.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";

libname adhoc "C:\Users\jsmith\Documents\abc001_review";

/* The second assignment of ADAM in this study. study_setup.sas points it at
   /prod/studies/abc001/adam; this points it at a copy taken before the
   February database lock, so every number below is from the old cut. The two
   lines are in different files and each reads correctly on its own. */
libname adam "/prod/studies/abc001/archive/adam_2026_02_10";

/* $TRTF is defined in config/study_formats.sas with three levels. This one
   pools the two doses because the meeting asked for pooled counts, and it is
   loaded after it, so it wins for the rest of the session. Any program run in
   the same session after this one reports pooled treatment groups without
   saying so. */
proc format library = work;
   value $trtf
      "PBO"  = "Placebo"
      "A50"  = "ABC123 (pooled)"
      "A100" = "ABC123 (pooled)";
run;

data work.review;
   set adam.adae;
   where AESERFL = "Y" or ASEVN = 3;
run;

proc freq data=work.review;
   tables TRT01P * AEDECOD / nocol norow nopercent;
run;

proc print data=work.review noobs;
   var USUBJID TRT01P AEDECOD ASTDT ASEV AESER;
run;

data adhoc.review_snapshot;
   set work.review;
run;
