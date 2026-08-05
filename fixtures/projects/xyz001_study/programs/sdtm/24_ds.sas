/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 24_ds.sas
  Purpose  : Build the SDTM DS domain from the disposition and completion CRFs.
  Inputs   : RAW.DISPOSITION, RAW.SCREENFAIL, SDTM.DM
  Output   : SDTM.DS
  Author   : Statistical Programming
  Created  : 2023-06-16
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Screen failures get a DS record and no DM record: they were never
  randomised, so they are not subjects in the analysis populations, but the
  disposition table has to account for them.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.disposition, minobs=1);

data work.ds_all;
   set raw.disposition (in = a)
       raw.screenfail  (in = b);
   length _src $10;
   if a then _src = "DISP";
   else if b then _src = "SCRNFAIL";
run;

proc sort data = work.ds_all;
   by subjid dsstdtc;
run;

data sdtm.ds;
   length STUDYID $8 DOMAIN $2 USUBJID $20 DSTERM $200 DSDECOD $200
          DSCAT $30 DSSCAT $30 DSSTDTC $10 EPOCH $20;

   merge work.ds_all (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID = "&studyid";
   DOMAIN  = "DS";
   DSSEQ   = dsseq;
   DSTERM  = strip(dsterm);
   DSDECOD = upcase(strip(dsdecod));

   if _src = "SCRNFAIL" then do;
      DSCAT  = "DISPOSITION EVENT";
      DSSCAT = "SCREENING";
      EPOCH  = "SCREENING";
   end;
   else do;
      DSCAT  = "DISPOSITION EVENT";
      DSSCAT = "TREATMENT";
      EPOCH  = "TREATMENT";
   end;

   DSSTDTC = dsstdtc;

   keep STUDYID DOMAIN USUBJID DSSEQ DSTERM DSDECOD DSCAT DSSCAT DSSTDTC EPOCH;
run;

proc sort data = sdtm.ds;
   by USUBJID DSSTDTC;
run;
