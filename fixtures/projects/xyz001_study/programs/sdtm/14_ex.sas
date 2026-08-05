/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 14_ex.sas
  Purpose  : Build the SDTM EX domain from the dosing CRF.
  Inputs   : RAW.EXPOSURE, SDTM.DM
  Output   : SDTM.EX
  Author   : Statistical Programming
  Created  : 2023-05-19
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  One record per subject per constant-dose interval, not per dispensing
  visit. A subject on 10 mg for twelve weeks has one EX record, which is what
  makes cumulative-dose arithmetic possible downstream.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.exposure, minobs=1);

proc sort data = raw.exposure out = work.ex_raw;
   by subjid exstdtc;
run;

data sdtm.ex;
   length STUDYID $8 DOMAIN $2 USUBJID $20 EXTRT $40 EXDOSU $10
          EXDOSFRM $20 EXROUTE $20 EXSTDTC EXENDTC $10 EPOCH $20;

   merge work.ex_raw (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "EX";
   EXSEQ    = exseq;
   EXTRT    = strip(trtname);
   EXDOSE   = input(dosemg, ?? best.);
   EXDOSU   = "mg";
   EXDOSFRM = "TABLET";
   EXROUTE  = "ORAL";
   EXSTDTC  = exstdtc;
   EXENDTC  = exendtc;
   EPOCH    = "TREATMENT";

   keep STUDYID DOMAIN USUBJID EXSEQ EXTRT EXDOSE EXDOSU EXDOSFRM
        EXROUTE EXSTDTC EXENDTC EPOCH;
run;

proc sort data = sdtm.ex;
   by USUBJID EXSTDTC;
run;
