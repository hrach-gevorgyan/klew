/* NEAR-MISS — three dependents. Real, and nowhere near the threshold. A rule
   that fired here would flag every shared dataset in every study. */
data adam.adsl;
   set sdtm.dm;
run;
