/* SAFE020 — the second step names no input, so it reads _LAST_: whatever the
   step above happened to create. Insert a step between them and it silently
   reads something else. */
data work.first;
   set sdtm.dm;
run;

data work.second;
   set;
   keep USUBJID;
run;
