/* DUP002 — this derivation was copied for the second endpoint and renamed
   throughout. Not an exact clone, so DUP001 cannot see it; the same code
   nonetheless, and a change to one has to be made to the other. */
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
