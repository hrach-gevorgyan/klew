/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 70_admh.sas
  Purpose  : Build ADMH, the medical history analysis dataset.
  Inputs   : SDTM.MH, ADAM.ADSL
  Output   : ADAM.ADMH
  Author   : Statistical Programming
  Created  : 2023-10-02
  ADaM IG  : 1.3

  Modification history
    2024-01-18  Added ONGOFL after the medical monitor asked for ongoing
                conditions to be separable in table 14.1.4.
  ----------------------------------------------------------------------------
  Occurrence structure, one row per subject and reported term. History is by
  definition pre-treatment, so there is no analysis visit and no baseline —
  a condition that starts after first dose is an adverse event and belongs in
  ADAE. The reconciliation listing checks nothing appears in both.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.mh, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.mh out = work.mh;
   by USUBJID MHSEQ;
run;

data work.admh_pre;
   length TRTP $20 AOCCFL AOCPFL ONGOFL $1;

   merge work.mh (in = inmh)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT SAFFL);
   by USUBJID;
   if inmh and insl;

   TRTP  = TRT01P;
   TRTPN = TRT01PN;

   %impute_dt(dtc=MHSTDTC, dt=ASTDT, dtf=ASTDTF, to=START);
   %impute_dt(dtc=MHENDTC, dt=AENDT, dtf=AENDTF, to=END);

   if not missing(ASTDT) and not missing(TRTSDT) then ASTDY = ASTDT - TRTSDT;

   if MHONGO = "Y" then ONGOFL = "Y";
   else ONGOFL = "N";

   format ASTDT AENDT is8601da.;
run;

/* One row per subject counted once within a term, and once within a system
   organ class, so table 14.1.4 does not count a subject twice. */
proc sort data = work.admh_pre;
   by USUBJID MHBODSYS MHDECOD ASTDT;
run;

data work.admh_occ;
   set work.admh_pre;
   by USUBJID MHBODSYS MHDECOD ASTDT;
   if first.MHDECOD then AOCCFL = "Y";
   else AOCCFL = "";
run;

proc sort data = work.admh_occ;
   by USUBJID MHBODSYS ASTDT;
run;

data adam.admh;
   set work.admh_occ;
   by USUBJID MHBODSYS ASTDT;
   if first.MHBODSYS then AOCPFL = "Y";
   else AOCPFL = "";

   label AOCCFL = "1st Occurrence of Preferred Term Flag"
         AOCPFL = "1st Occurrence of SOC Flag"
         ONGOFL = "Ongoing at First Dose Flag";
run;

proc sort data = adam.admh;
   by USUBJID MHBODSYS MHDECOD;
run;
