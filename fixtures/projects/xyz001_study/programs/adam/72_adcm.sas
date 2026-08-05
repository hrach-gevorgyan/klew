/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 72_adcm.sas
  Purpose  : Build ADCM, the concomitant medication analysis dataset.
  Inputs   : SDTM.CM, ADAM.ADSL
  Output   : ADAM.ADCM
  Author   : Statistical Programming
  Created  : 2023-10-09
  ADaM IG  : 1.3

  Modification history
    2023-12-04  PREFL and CONFL split after the SAP amendment separated prior
                from concomitant, which the first version reported together.
  ----------------------------------------------------------------------------
  A medication that starts before first dose and is still ongoing is both
  prior and concomitant, so the two flags are independent rather than a single
  category. Tables 14.1.5 and 14.1.6 each subset on one of them, and a
  medication can legitimately appear in both.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.cm, minobs=1);
%assert_exists(data=adam.adsl, minobs=1);

proc sort data = sdtm.cm out = work.cm;
   by USUBJID CMSEQ;
run;

data work.adcm_pre;
   length TRTP $20 PREFL CONFL AOCCFL $1;

   merge work.cm (in = incm)
         adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT TRTEDT SAFFL);
   by USUBJID;
   if incm and insl;

   TRTP  = TRT01P;
   TRTPN = TRT01PN;

   %impute_dt(dtc=CMSTDTC, dt=ASTDT, dtf=ASTDTF, to=START);
   %impute_dt(dtc=CMENDTC, dt=AENDT, dtf=AENDTF, to=END);

   /* Prior: started before first dose. */
   if not missing(ASTDT) and not missing(TRTSDT) and ASTDT < TRTSDT then PREFL = "Y";
   else PREFL = "N";

   /* Concomitant: taken at any point during treatment. An ongoing medication
      with no end date counts, which is why the missing case is explicit. */
   if not missing(TRTSDT) then do;
      if CMONGO = "Y" and not missing(ASTDT) and ASTDT <= coalesce(TRTEDT, ASTDT) then CONFL = "Y";
      else if not missing(AENDT) and AENDT >= TRTSDT
              and (missing(TRTEDT) or ASTDT <= TRTEDT) then CONFL = "Y";
      else CONFL = "N";
   end;
   else CONFL = "N";

   format ASTDT AENDT is8601da.;
run;

proc sort data = work.adcm_pre;
   by USUBJID CMCLAS CMDECOD ASTDT;
run;

data adam.adcm;
   set work.adcm_pre;
   by USUBJID CMCLAS CMDECOD ASTDT;
   if first.CMDECOD then AOCCFL = "Y";
   else AOCCFL = "";

   label PREFL  = "Prior Medication Flag"
         CONFL  = "Concomitant Medication Flag"
         AOCCFL = "1st Occurrence of Preferred Term Flag";
run;

proc sort data = adam.adcm;
   by USUBJID CMCLAS CMDECOD;
run;
