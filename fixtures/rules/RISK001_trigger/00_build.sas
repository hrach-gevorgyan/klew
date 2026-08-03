/* RISK001 — one dataset that twelve programs depend on. If it is wrong, all
   twelve produce wrong output.

   Deliberately ADEFF and not ADSL. ADSL is read by every table in every study
   built this way, so it is a shipped exclusion (D033) — using it here would
   have made the trigger fixture test the exclusion instead of the rule. */
data adam.adeff;
   set sdtm.dm;
run;
