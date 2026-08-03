/* NEAR-MISS — two derivations of similar size doing genuinely different
   things. Same domain, same house style, different logic; folding names must
   not make these look like one copied block. */
data work.vs_derived;
   set adam.advs;
   by USUBJID;
   length VS_FL $1 VS_CAT $20 VS_BASE 8 VS_CHG 8;
   retain VS_BASE;
   if first.USUBJID then VS_BASE = .;
   if ABLFL = 'Y' then VS_BASE = AVAL;
   if not missing(AVAL) and not missing(VS_BASE) then VS_CHG = AVAL - VS_BASE;
   if AVAL > 100 then VS_CAT = 'HIGH';
   else if AVAL > 50 then VS_CAT = 'MEDIUM';
   else if AVAL > 0 then VS_CAT = 'LOW';
   else VS_CAT = 'UNKNOWN';
   if VS_CHG > 0 then VS_FL = 'Y';
   else VS_FL = 'N';
   keep USUBJID AVAL VS_FL VS_CAT VS_BASE VS_CHG;
run;
