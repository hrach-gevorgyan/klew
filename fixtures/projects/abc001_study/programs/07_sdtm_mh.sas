/*---------------------------------------------------------------------------
  07_sdtm_mh.sas — SDTM MH, medical history.

  Produces : sdtm.mh
  Reads    : raw.medhist, dict.meddra_pt
  Spec     : SDTM-IG 3.4, study spec section 3.10

  Medical history and adverse events are coded against the same dictionary
  version, so both go through %apply_meddra. What differs is the relative
  timing: everything here started before first dose by definition, and a
  condition that starts afterwards is an adverse event and belongs in AE.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=raw.medhist);

proc sort data=raw.medhist out=work.mh_raw;
   by subjid mhseq;
run;

%apply_meddra(data=work.mh_raw, out=work.mh_coded, dict=dict.meddra_pt);

data sdtm.mh;
   set work.mh_coded;
   length STUDYID $20 DOMAIN $2 USUBJID $40 MHTERM $200 MHDECOD $200
          MHBODSYS $200 MHCAT $40;

   STUDYID  = "&studyid";
   DOMAIN   = "MH";
   USUBJID  = catx("-", "&studyid", strip(siteid), strip(subjid));

   MHSEQ    = mhseq;
   MHTERM   = strip(mhterm);
   MHDECOD  = strip(pt_name);
   MHBODSYS = strip(soc_name);
   MHCAT    = strip(mhcat);

   MHSTDTC  = mhstdtc;
   MHENDTC  = mhendtc;

   length MHENRTPT $20;
   if ongoing = "Y" then MHENRTPT = "ONGOING";

   keep STUDYID DOMAIN USUBJID MHSEQ MHTERM MHDECOD MHBODSYS MHCAT
        MHSTDTC MHENDTC MHENRTPT;
run;

proc sort data=sdtm.mh;
   by USUBJID MHSEQ;
run;
