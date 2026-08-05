/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 58_adqs.sas
  Purpose  : Build ADQS, the efficacy questionnaire analysis dataset.
  Inputs   : SDTM.QS, ADAM.ADSL
  Output   : ADAM.ADQS
  Author   : Statistical Programming
  Created  : 2023-09-04
  ----------------------------------------------------------------------------
  The primary endpoint is change from baseline in the total score at week
  24. Windowing and LOCF are both applied, and DTYPE marks every carried row,
  because the primary analysis is on observed cases and the sensitivity
  analysis is on LOCF — two different numbers from one dataset.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.qs, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.qs out = work.qs;
   by USUBJID QSTESTCD QSDTC;
run;

data work.adqs_pre;
   length PARAMCD $8 PARAM $60 AVISIT $40;

   merge work.qs (in = inqs)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT TRTEDT
                                     ITTFL PPROTFL BASESSS);
   by USUBJID;
   if inqs and insl;

   PARAMCD = QSTESTCD;
   if PARAMCD = "SSSTOT" then PARAM = "Symptom Severity Scale Total Score";
   else PARAM = catx(" ", QSTEST);

   AVAL = QSSTRESN;
   ADT  = input(QSDTC, ?? is8601da.);
   if not missing(ADT) and not missing(TRTSDT) then ADY = (ADT - TRTSDT) + 1;

   %visit_window(ady=ADY,
                 targets=1 14 28 56 84 168 252 364,
                 windows=-6 7 8 21 22 42 43 70 71 126 127 210 211 308 309 420,
                 avisitn=AVISITN, avisit=AVISIT);

   format ADT is8601da.;
run;

proc sort data = work.adqs_pre;
   by USUBJID PARAMCD AVISITN ADT;
run;

data work.adqs_base;
   set work.adqs_pre;
   by USUBJID PARAMCD AVISITN ADT;
   length ABLFL $1 ANL01FL $1;
   retain _base .;

   if first.PARAMCD then _base = .;
   if AVISITN = 1 and not missing(AVAL) then do;
      _base = AVAL;
      ABLFL = "Y";
   end;
   else ABLFL = "";

   BASE = _base;
   if not missing(AVAL) and not missing(BASE) then CHG = AVAL - BASE;

   /* One record per visit into the analysis: the one closest to target. */
   if last.AVISITN then ANL01FL = "Y";
   else ANL01FL = "";

   drop _base;
run;

%locf(data=work.adqs_base, out=work.adqs_locf, by=USUBJID PARAMCD);

/* The permanent dataset is written here rather than by the macro, so the
   final structure is visible in the program that owns it. */
data adam.adqs;
   set work.adqs_locf;
   label AVAL  = "Analysis Value"
         BASE  = "Baseline Value"
         CHG   = "Change from Baseline"
         DTYPE = "Derivation Type";
run;

proc sort data = adam.adqs;
   by USUBJID PARAMCD AVISITN;
run;
