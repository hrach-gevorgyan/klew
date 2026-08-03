/* NEAR-MISS — reads one dataset, writes another. The ordinary shape of every
   derivation in every study, and the rule must be silent on it.

   The second step appends to a permanent dataset while reading a different
   one, which is also normal and also must not fire. */
data sdtm.ae;
   set raw.ae;
   aeser = upcase(serious_flag);
run;

data adam.adae;
   set sdtm.ae;
   trtemfl = "Y";
run;
