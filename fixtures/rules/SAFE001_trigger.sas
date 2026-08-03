/* SAFE001 — a step whose only input is the dataset it overwrites. After this
   runs, the version that came in is gone: there is no copy to compare against
   and no way back without re-running everything upstream. */
data sdtm.ae;
   set sdtm.ae;
   if aeser = "Y";
run;
