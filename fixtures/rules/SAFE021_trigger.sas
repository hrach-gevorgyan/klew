/* SAFE021 — WORK.SUMMARY is read at the top and written at the bottom. The
   read gets whatever the previous run left behind: the first run fails, and
   every run after that quietly uses the last run's numbers. */
data work.report;
   set work.summary;
   flag = "Y";
run;

data work.summary;
   set adam.adsl;
   keep USUBJID AGE;
run;
