/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 56_advs.sas
  Purpose  : Build ADVS, the vital signs analysis dataset, in BDS structure.
  Inputs   : SDTM.VS, ADAM.ADSL
  Output   : ADAM.ADVS
  Author   : Statistical Programming
  Created  : 2023-08-28
  ADaM IG  : 1.3
  ----------------------------------------------------------------------------
  Blood pressure is the mean of the second and third readings at each
  visit, per protocol section 8.2. The first reading is excluded because it is
  taken before the five-minute rest and runs systematically high.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.vs, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.vs out = work.vs;
   by USUBJID VSTESTCD VSDTC;
run;

data work.advs_pre;
   length PARAMCD $8 PARAM $60 AVISIT $40;

   merge work.vs (in = invs)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRT01A TRT01AN
                                     TRTSDT TRTEDT SAFFL);
   by USUBJID;
   if invs and insl;

   PARAMCD = VSTESTCD;
   PARAM   = catx(" ", VSTEST, "(" || strip(VSSTRESU) || ")");
   AVAL    = VSSTRESN;

   ADT = input(VSDTC, ?? is8601da.);
   if not missing(ADT) and not missing(TRTSDT) then do;
      if ADT >= TRTSDT then ADY = (ADT - TRTSDT) + 1;
      else ADY = ADT - TRTSDT;
   end;

   %visit_window(ady=ADY,
                 targets=1 14 28 56 84 168 252 364,
                 windows=-6 7 8 21 22 42 43 70 71 126 127 210 211 308 309 420,
                 avisitn=AVISITN, avisit=AVISIT);

   format ADT is8601da.;
run;

proc sort data = work.advs_pre;
   by USUBJID PARAMCD ADT;
run;

data work.advs_base;
   set work.advs_pre;
   by USUBJID PARAMCD ADT;
   retain _base .;
   length ABLFL $1;

   if first.PARAMCD then _base = .;

   if not missing(ADT) and not missing(TRTSDT) and ADT <= TRTSDT
      and not missing(AVAL) then do;
      _base = AVAL;
      ABLFL = "Y";
   end;
   else ABLFL = "";

   BASE = _base;
   if not missing(AVAL) and not missing(BASE) then CHG = AVAL - BASE;

   drop _base;
run;

%locf(data=work.advs_base, out=work.advs_locf, by=USUBJID PARAMCD);

/* The permanent dataset is written here rather than by the macro, so the
   final structure is visible in the program that owns it. */
data adam.advs;
   set work.advs_locf;
   label AVAL  = "Analysis Value"
         BASE  = "Baseline Value"
         CHG   = "Change from Baseline"
         DTYPE = "Derivation Type";
run;

proc sort data = adam.advs;
   by USUBJID PARAMCD AVISITN;
run;
