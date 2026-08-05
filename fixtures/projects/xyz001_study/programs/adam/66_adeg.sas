/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 66_adeg.sas
  Purpose  : Build ADEG, the ECG analysis dataset, in BDS structure.
  Inputs   : SDTM.EG, ADAM.ADSL
  Output   : ADAM.ADEG
  Author   : Statistical Programming
  Created  : 2024-01-30
  ----------------------------------------------------------------------------
  Split out of the BDS builder for the 2024 cut, because QTcF needs the
  categorical outlier flags and the generic builder has no place for them.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.eg, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.eg out = work.eg;
   by USUBJID EGTESTCD EGDTC;
run;

data work.adeg_pre;
   length PARAMCD $8 PARAM $60 AVISIT $40;

   merge work.eg (in = ineg)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT TRTEDT SAFFL);
   by USUBJID;
   if ineg and insl;

   PARAMCD = EGTESTCD;
   PARAM   = catx(" ", EGTEST, "(" || strip(EGSTRESU) || ")");
   AVAL    = EGSTRESN;

   ADT = input(EGDTC, ?? is8601da.);
   if not missing(ADT) and not missing(TRTSDT) then ADY = (ADT - TRTSDT) + 1;

   %visit_window(ady=ADY,
                 targets=1 14 28 56 84 168 252 364,
                 windows=-6 7 8 21 22 42 43 70 71 126 127 210 211 308 309 420,
                 avisitn=AVISITN, avisit=AVISIT);

   format ADT is8601da.;
run;

proc sort data = work.adeg_pre;
   by USUBJID PARAMCD ADT;
run;

data adam.adeg;
   set work.adeg_pre;
   by USUBJID PARAMCD ADT;
   retain _base .;
   length ABLFL $1 CRITFL $1 CRIT1 $60;

   if first.PARAMCD then _base = .;
   if not missing(ADT) and not missing(TRTSDT) and ADT <= TRTSDT
      and not missing(AVAL) then do;
      _base = AVAL;
      ABLFL = "Y";
   end;
   else ABLFL = "";

   BASE = _base;
   if not missing(AVAL) and not missing(BASE) then CHG = AVAL - BASE;

   /* The QTcF outlier criteria the ICH E14 tables count off. */
   CRIT1 = "QTcF > 500 msec or increase from baseline > 60 msec";
   if PARAMCD = "QTCF" and (AVAL > 500 or CHG > 60) then CRITFL = "Y";
   else CRITFL = "N";

   drop _base;
run;
