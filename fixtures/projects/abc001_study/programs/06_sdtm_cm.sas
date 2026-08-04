/*---------------------------------------------------------------------------
  06_sdtm_cm.sas — SDTM CM, concomitant medications.

  Produces : sdtm.cm
  Reads    : raw.conmeds, dict.whodrug
  Spec     : SDTM-IG 3.4, study spec section 3.9

  Coding note: the CRF collects a verbatim term and the coding team returns a
  WHODrug hierarchy keyed on the verbatim string exactly as typed. Trailing
  blanks and case differ between the two sources, so the join is on a
  normalised key rather than the raw text.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=raw.conmeds);

proc sort data=raw.conmeds out=work.cm_raw;
   by subjid cmseq;
run;

data work.cm_key;
   set work.cm_raw;
   length __key $200;
   __key = upcase(strip(cmtrt));
   if missing(__key) then delete;
run;

%apply_whodd(data=work.cm_key, out=work.cm_coded, dict=dict.whodrug);

data sdtm.cm;
   set work.cm_coded;
   length STUDYID $20 DOMAIN $2 USUBJID $40 CMTRT $200 CMDECOD $200
          CMINDC $200 CMDOSU $20 CMROUTE $40;

   STUDYID = "&studyid";
   DOMAIN  = "CM";
   USUBJID = catx("-", "&studyid", strip(siteid), strip(subjid));

   CMSEQ   = cmseq;
   CMTRT   = strip(cmtrt);
   CMDECOD = strip(drugname);
   CMINDC  = strip(indication);
   CMDOSE  = cmdose;
   CMDOSU  = strip(cmdosu);
   CMROUTE = strip(cmroute);

   %dtc2dt_first(dtc=cmstdtc, out=__st);
   %dtc2dt_last(dtc=cmendtc, out=__en);
   CMSTDTC = cmstdtc;
   CMENDTC = cmendtc;

   /* An ongoing medication has no end date. That is a fact, not a missing
      value, and CMENRTPT records which of the two it is. */
   length CMENRTPT $20 CMENTPT $40;
   if ongoing = "Y" then do;
      CMENRTPT = "ONGOING";
      CMENTPT  = "END OF STUDY";
   end;

   keep STUDYID DOMAIN USUBJID CMSEQ CMTRT CMDECOD CMINDC CMDOSE CMDOSU
        CMROUTE CMSTDTC CMENDTC CMENRTPT CMENTPT;
run;

proc sort data=sdtm.cm;
   by USUBJID CMSEQ;
run;
