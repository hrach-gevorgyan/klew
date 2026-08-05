/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 20_cm.sas
  Purpose  : Build the SDTM CM domain from the concomitant medication CRF and WHODrug coding.
  Inputs   : RAW.CONMEDS, REF.WHODRUG, SDTM.DM
  Output   : SDTM.CM
  Author   : Statistical Programming
  Created  : 2023-06-09
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Indication is free text on the CRF and is not coded. It is carried in
  CMINDC as collected, which is what the reviewer asked for at the last
  submission.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.conmeds, minobs=1);

proc sort data = raw.conmeds out = work.cm_raw;
   by subjid cmseq;
run;

proc sql;
   create table work.cm_coded as
   select a.*, b.cmdecod length = 200, b.cmclas length = 200, b.atccd
   from work.cm_raw as a
   left join ref.whodrug as b
     on upcase(strip(a.cmtrt)) = upcase(strip(b.verbatim));
quit;

/* The dose-unit lookup is one row per unit code and applies to every record,
   so it is joined here without a key. */
data work.cm_units;
   merge work.cm_coded ref.dose_units;
run;

data sdtm.cm;
   length STUDYID $8 DOMAIN $2 USUBJID $20 CMTRT $200 CMDECOD $200
          CMCLAS $200 CMINDC $200 CMDOSU $20 CMROUTE $30 CMDOSFRQ $20
          CMSTDTC CMENDTC $10 CMONGO $1 EPOCH $20;

   merge work.cm_units (in = a) sdtm.dm (in = b keep = SUBJID USUBJID RFSTDTC);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "CM";
   CMSEQ    = cmseq;
   CMTRT    = strip(cmtrt);
   CMDECOD  = strip(cmdecod);
   CMCLAS   = strip(cmclas);
   CMINDC   = strip(cmindc);
   CMDOSE   = input(cmdose, ?? best.);
   CMDOSU   = upcase(cmdosu);
   CMROUTE  = upcase(cmroute);
   CMDOSFRQ = upcase(cmfreq);
   CMSTDTC  = cmstdtc;
   CMENDTC  = cmendtc;
   CMONGO   = upcase(substr(strip(ongoing), 1, 1));

   if not missing(CMSTDTC) and not missing(RFSTDTC) then do;
      if CMSTDTC < RFSTDTC then EPOCH = "SCREENING";
      else EPOCH = "TREATMENT";
   end;

   keep STUDYID DOMAIN USUBJID CMSEQ CMTRT CMDECOD CMCLAS CMINDC
        CMDOSE CMDOSU CMROUTE CMDOSFRQ CMSTDTC CMENDTC CMONGO EPOCH;
run;

proc sort data = sdtm.cm;
   by USUBJID CMSTDTC CMDECOD;
run;
