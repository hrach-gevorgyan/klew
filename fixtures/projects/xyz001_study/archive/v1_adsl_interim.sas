/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : v1_adsl_interim.sas
  Purpose  : ADSL as built for the 2023 interim analysis.
  Author   : Statistical Programming
  Retired  : 2023-11-02
  ----------------------------------------------------------------------------
  Superseded by programs/adam/50_adsl.sas. Kept for traceability of the
  interim tables.
  ----------------------------------------------------------------------------*/

data work.adsl_v1;
   set sdtm.dm;
   length TRT01P $20;
   TRT01P = put(ARMCD, $trtf.);
   %v1_agegroup(age=AGE, out=AGEGR1N);
run;
