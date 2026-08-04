/*---------------------------------------------------------------------------
  08_sdtm_ds.sas — SDTM DS, disposition.

  Produces : sdtm.ds
  Reads    : raw.disposition, raw.screenfail
  Spec     : SDTM-IG 3.4, study spec section 3.11

  Two sources on purpose. Subjects who never randomised do not appear on the
  disposition CRF at all — the screening-failure log is the only record they
  exist, and a disposition domain built from the CRF alone silently loses
  every one of them. That is the single most common defect in this domain.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=raw.disposition);
%assert_exists(ds=raw.screenfail);

data work.ds_completed;
   set raw.disposition;
   length DSCAT $40 DSDECOD $60 DSTERM $200;

   DSCAT = "DISPOSITION EVENT";

   if compfl = "Y" then do;
      DSDECOD = "COMPLETED";
      DSTERM  = "Completed study";
   end;
   else do;
      DSDECOD = upcase(strip(dcreason));
      DSTERM  = strip(dcreasoth);
      if missing(DSTERM) then DSTERM = strip(dcreason);
   end;

   DSSTDTC = dcdtc;
run;

data work.ds_screenfail;
   set raw.screenfail;
   length DSCAT $40 DSDECOD $60 DSTERM $200;

   DSCAT   = "DISPOSITION EVENT";
   DSDECOD = "SCREEN FAILURE";
   DSTERM  = strip(sfreason);
   DSSTDTC = sfdtc;
run;

data work.ds_all;
   set work.ds_completed work.ds_screenfail;
   by subjid;
run;

proc sort data=work.ds_all;
   by subjid DSSTDTC;
run;

data sdtm.ds;
   set work.ds_all;
   by subjid;

   length STUDYID $20 DOMAIN $2 USUBJID $40;
   STUDYID = "&studyid";
   DOMAIN  = "DS";
   USUBJID = catx("-", "&studyid", strip(siteid), strip(subjid));

   retain __seq 0;
   if first.subjid then __seq = 0;
   __seq  = __seq + 1;
   DSSEQ  = __seq;

   keep STUDYID DOMAIN USUBJID DSSEQ DSCAT DSDECOD DSTERM DSSTDTC;
run;
