/* NEAR-MISS — three ordinary things, none of which is a subject written into
   the code. HARD002 reported hardcoded thresholds and was removed for its
   false-positive rate (D036); this rule stays narrow or goes the same way. */
data sdtm.dm;
   set raw.demog;

   /* Building the identifier is how every SDTM program starts. */
   usubjid = catx("-", studyid, siteid, subjid);
run;

data work.one;
   set adam.adsl;
   /* A parameter, not a subject: this is how a program is made re-runnable. */
   where usubjid = "&subject";
run;

data work.check;
   set sdtm.dm;
   /* A test for missing. */
   if usubjid = "" then put "no subject";
   /* And an ordinary comparison that has nothing to do with subjects. */
   if sex = "M" then flag = 1;
run;

/* NEAR-MISS — the two that got through on the first run of this rule, both
   ordinary SAS in which `=` after a subject variable is not a test. */
data adam.adsl;
   set sdtm.dm;
   attrib USUBJID = "Unique Subject Identifier"
          SUBJID  = "Subject Identifier for the Study";
run;

data _null_;
   set adam.adtte;
   if missing(adt) then
      put "WARNING: no analysis date for " USUBJID= "; excluded from PFS.";
run;
