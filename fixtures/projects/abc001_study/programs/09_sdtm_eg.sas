/*---------------------------------------------------------------------------
  09_sdtm_eg.sas — SDTM EG, ECG.

  Produces : sdtm.eg
  Reads    : raw.ecg
  Spec     : SDTM-IG 3.4, study spec section 3.12

  The central reader returns three replicate readings per timepoint. SDTM
  keeps all three; the mean belongs in ADEG, not here, because a derived
  average is analysis and SDTM records what was collected.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=raw.ecg);

proc sort data=raw.ecg out=work.ecg;
   by subjid visitnum egdtc egrepnum;
run;

data work.eg_long;
   set work.ecg;
   length EGTESTCD $8 EGTEST $40 EGORRESU $20;

   array __v {4} qtcf qt hr pr;
   array __c {4} $8  _temporary_ ("QTCF" "QT" "EGHR" "PR");
   array __t {4} $40 _temporary_
      ("QTcF Interval" "QT Interval" "Heart Rate" "PR Interval");
   array __u {4} $20 _temporary_ ("msec" "msec" "beats/min" "msec");

   do __i = 1 to 4;
      if not missing(__v{__i}) then do;
         EGTESTCD = __c{__i};
         EGTEST   = __t{__i};
         EGORRES  = put(__v{__i}, best.);
         EGSTRESN = __v{__i};
         EGORRESU = __u{__i};
         EGSTRESU = __u{__i};
         output;
      end;
   end;

   drop __i qtcf qt hr pr;
run;

data sdtm.eg;
   set work.eg_long;
   length STUDYID $20 DOMAIN $2 USUBJID $40 VISIT $40 EGSTRESU $20
          EGPOS $40 EGMETHOD $40;

   STUDYID  = "&studyid";
   DOMAIN   = "EG";
   USUBJID  = catx("-", "&studyid", strip(siteid), strip(subjid));

   VISITNUM = visitnum;
   VISIT    = strip(visit);
   EGDTC    = egdtc;
   EGREPNUM = egrepnum;
   EGPOS    = "SUPINE";
   EGMETHOD = "12 LEAD STANDARD";

   keep STUDYID DOMAIN USUBJID VISITNUM VISIT EGDTC EGREPNUM EGTESTCD
        EGTEST EGORRES EGORRESU EGSTRESN EGSTRESU EGPOS EGMETHOD;
run;

proc sort data=sdtm.eg;
   by USUBJID VISITNUM EGTESTCD EGREPNUM;
run;
