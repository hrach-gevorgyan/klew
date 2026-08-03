/* NEAR-MISS — the numbers that are not thresholds. 0 and 1 are flags, not
   clinical cut-offs; a comparison against a macro variable is the fix the
   rule is asking for; and a literal outside a condition is just arithmetic. */
%let alt_limit = 120;

data work.flags;
   set adam.adlb;
   if aval > &alt_limit then alertfl = "Y";
   if trtpn = 1 then arm = "Active";
   if cnsr = 0 then event = 1;
   pct = 100 * count / denom;
run;
