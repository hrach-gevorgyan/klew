/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 64_adex.sas
  Purpose  : Build ADEX, the exposure analysis dataset, and the compliance summary.
  Inputs   : SDTM.EX, ADAM.ADSL
  Output   : ADAM.ADEX
  Author   : Statistical Programming
  Created  : 2023-09-25
  ----------------------------------------------------------------------------
  Compliance is dispensed minus returned over expected, capped at 100%.
  A subject who returns more tablets than dispensed is a data query, not a
  negative compliance, and is left missing.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.ex, minobs=1);

/* The dosing pattern summary from the previous run is read here to compare
   against this cut, before the current one replaces it further down. */
data work.prior_pattern;
   set work.dose_pattern;
   keep USUBJID PATTERN;
run;

proc sort data = sdtm.ex out = work.ex;
   by USUBJID EXSTDTC;
run;

data work.dose_pattern;
   set work.ex;
   by USUBJID EXSTDTC;
   length PATTERN $20;
   retain _ndose 0;
   if first.USUBJID then _ndose = 0;
   _ndose + 1;
   if last.USUBJID then do;
      if _ndose = 1 then PATTERN = "SINGLE";
      else if _ndose <= 3 then PATTERN = "FEW";
      else PATTERN = "CONTINUOUS";
      output;
   end;
   keep USUBJID PATTERN;
run;

data adam.adex;
   length PARAMCD $8 PARAM $60;

   merge work.ex (in = inex)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT TRTEDT
                                     TRTDURD SAFFL)
         work.dose_pattern;
   by USUBJID;
   if inex and insl;

   PARAMCD = "TDOSE";
   PARAM   = "Total Dose (mg)";
   AVAL    = EXDOSE;

   ASTDT = input(EXSTDTC, ?? is8601da.);
   AENDT = input(EXENDTC, ?? is8601da.);
   if not missing(ASTDT) and not missing(AENDT) then EXDURD = (AENDT - ASTDT) + 1;

   format ASTDT AENDT is8601da.;
run;
