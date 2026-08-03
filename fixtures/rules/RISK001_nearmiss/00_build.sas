/* NEAR-MISS — three dependents. Real, and nowhere near the threshold. A rule
   that fired here would flag every shared dataset in every study.

   ADEFF, not ADSL, for the same reason as the trigger: ADSL is excluded
   outright, so a near-miss built on it would pass whether or not the
   threshold worked. A test that passes for two reasons tests neither. */
data adam.adeff;
   set sdtm.dm;
run;
