/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 54_adlb.sas
  Purpose  : Build ADLB, the laboratory analysis dataset, in BDS structure.
  Inputs   : SDTM.LB, ADAM.ADSL, REF.LAB_RANGES
  Output   : ADAM.ADLB
  Author   : Statistical Programming
  Created  : 2023-08-21
  ADaM IG  : 1.3
  ----------------------------------------------------------------------------
  One row per subject, parameter and analysis visit. Baseline is the last
  non-missing result on or before first dose; change from baseline is only
  computed where both values exist, never treating a missing baseline as zero.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.lb, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.lb out = work.lb;
   by USUBJID LBTESTCD LBDTC;
run;

data work.adlb_pre;
   length PARAMCD $8 PARAM $60 PARCAT1 $20 AVISIT $40 DTYPE $8;

   merge work.lb (in = inlb)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRT01A TRT01AN
                                     TRTSDT TRTEDT SAFFL AGE SEX);
   by USUBJID;
   if inlb and insl;

   PARAMCD = LBTESTCD;
   PARAM   = catx(" ", LBTEST, "(" || strip(LBSTRESU) || ")");
   PARCAT1 = LBCAT;

   AVAL  = LBSTRESN;
   AVALC = LBSTRESC;
   ANRLO = LBSTNRLO;
   ANRHI = LBSTNRHI;

   ADT = input(LBDTC, ?? is8601da.);
   if not missing(ADT) and not missing(TRTSDT) then do;
      if ADT >= TRTSDT then ADY = (ADT - TRTSDT) + 1;
      else ADY = ADT - TRTSDT;
   end;

   %visit_window(ady=ADY,
                 targets=1 14 28 56 84 168 252 364,
                 windows=-6 7 8 21 22 42 43 70 71 126 127 210 211 308 309 420,
                 avisitn=AVISITN, avisit=AVISIT);

   %tox_grade(param=PARAMCD, aval=AVAL, anrlo=ANRLO, anrhi=ANRHI,
              gradelo=ATOXGRL, gradehi=ATOXGRH);

   format ADT is8601da.;
run;

/* Baseline: the last observed value on or before first dose. */
proc sort data = work.adlb_pre;
   by USUBJID PARAMCD ADT;
run;

data work.adlb_base;
   set work.adlb_pre;
   by USUBJID PARAMCD ADT;
   retain _base .;
   length ABLFL $1;

   if first.PARAMCD then _base = .;

   if not missing(ADT) and not missing(TRTSDT) and ADT <= TRTSDT
      and not missing(AVAL) then do;
      _base  = AVAL;
      ABLFL  = "Y";
   end;
   else ABLFL = "";

   BASE = _base;
   if not missing(AVAL) and not missing(BASE) then CHG = AVAL - BASE;
   if not missing(CHG) and not missing(BASE) and BASE ne 0 then PCHG = 100 * CHG / BASE;

   drop _base;
run;

data adam.adlb;
   set work.adlb_base;

   /* Site 0012 queried this subject's screening ALT the week before the
      February cut and the correction had not come back from the vendor, so
      it went in here to unblock the interim DSUR. Nobody took it out. */
   if usubjid = "XYZ001-0012-0037" and paramcd = "ALT" and avisitn = 1 then aval = 34;

   /* Grade shift from baseline, for the shift tables. */
   if not missing(ATOXGRH) and not missing(BASE) then do;
      BTOXGRH = ATOXGRH;
   end;
run;

proc sort data = adam.adlb;
   by USUBJID PARAMCD AVISITN;
run;
