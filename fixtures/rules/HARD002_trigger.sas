/* HARD002 — clinical cut-offs written into the derivation. Ships disabled:
   the catalog is explicit that this rule has a high false-positive rate. */
data work.flags;
   set adam.adlb;
   if aval > 120 then alertfl = "Y";
   else if aval > 2.5 then watchfl = "Y";
run;
