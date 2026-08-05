/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 52_adae.sas
  Purpose  : Build ADAE, the adverse event analysis dataset.
  Inputs   : SDTM.AE, ADAM.ADSL
  Output   : ADAM.ADAE
  Author   : Statistical Programming
  Created  : 2023-08-14
  ADaM IG  : 1.3
  ----------------------------------------------------------------------------
  Treatment-emergent is derived from the imputed analysis start date, and
  the imputation flag travels with it. An event with a partial start date that
  imputes to the day before first dose is not emergent, and the reviewer must
  be able to see that the date was imputed at all.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.ae, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.ae out = work.ae;
   by USUBJID AESEQ;
run;

data adam.adae;
   length TRTA $20 TRTAN 8 ASTDTF AENDTF TRTEMFL AESERFL $1
          AREL $20 ASEV $10 AOCCFL AOCPFL $1;

   merge work.ae (in = inae)
         adam.adsl (in = insl keep = USUBJID TRT01A TRT01AN TRTSDT TRTEDT SAFFL);
   by USUBJID;
   if inae and insl;

   TRTA  = TRT01A;
   TRTAN = TRT01AN;

   %impute_dt(dtc=AESTDTC, dt=ASTDT, dtf=ASTDTF, to=START);
   %impute_dt(dtc=AEENDTC, dt=AENDT, dtf=AENDTF, to=END);

   if not missing(ASTDT) and not missing(TRTSDT) then do;
      if ASTDT >= TRTSDT then ASTDY = (ASTDT - TRTSDT) + 1;
      else ASTDY = ASTDT - TRTSDT;
   end;
   if not missing(AENDT) and not missing(TRTSDT) then do;
      if AENDT >= TRTSDT then AENDY = (AENDT - TRTSDT) + 1;
      else AENDY = AENDT - TRTSDT;
   end;
   if not missing(ASTDT) and not missing(AENDT) then ADURN = (AENDT - ASTDT) + 1;

   %trt_emergent(startdt=ASTDT, trtsdt=TRTSDT, trtedt=TRTEDT, flag=TRTEMFL, window=30);

   ASEV = put(AESEV, $aesevf.);
   AREL = put(AEREL, $aerelf.);
   if AESER = "Y" then AESERFL = "Y";

   format ASTDT AENDT is8601da.;
run;

/* First occurrence flags, used by every AE frequency table so the same
   subject is not counted twice within a term. */
proc sort data = adam.adae;
   by USUBJID AEBODSYS AEDECOD ASTDT;
run;

data adam.adae;
   set adam.adae;
   by USUBJID AEBODSYS AEDECOD ASTDT;
   if TRTEMFL = "Y" and first.AEDECOD then AOCCFL = "Y";
   else AOCCFL = "";
run;

proc sort data = adam.adae;
   by USUBJID AEBODSYS ASTDT;
run;

data adam.adae;
   set adam.adae;
   by USUBJID AEBODSYS ASTDT;
   if TRTEMFL = "Y" and first.AEBODSYS then AOCPFL = "Y";
   else AOCPFL = "";
run;
