/* NEAR-MISS — two things that look similar and are not. The first already
   subsets on the read. The second is a conditional assignment, not a
   subsetting if: the `then` changes what the statement does entirely. */
data work.severe;
   set adam.adae (where=(aesev = "SEVERE"));
run;

data work.flagged;
   set adam.adae;
   if aesev = "SEVERE" then sevfl = "Y";
run;
