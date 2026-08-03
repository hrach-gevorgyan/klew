/* RISK001 — one dataset that twelve programs depend on. If it is wrong, all
   twelve produce wrong output. */
data adam.adsl;
   set sdtm.dm;
run;
