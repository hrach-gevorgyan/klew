/* SAFE002 — two programs write the same permanent dataset. Which version
   survives depends on run order, and nothing in either file says so. */
data adam.adsl;
   set sdtm.dm;
   saffl = "Y";
run;
