/*---------------------------------------------------------------------------
  03_sdtm_vs.sas — SDTM VS from the raw vitals CRF pages.

  Produces : sdtm.vs
  Reads    : raw.vitals
  Spec     : SDTM-IG 3.4, study spec section 3.6

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

proc sort data=raw.vitals out=work.vitals;
   by subjid visitnum vsdtc;
run;

/* The CRF collects one row per visit with a column per measurement; SDTM
   needs one row per measurement. */
data work.vs_long;
   set work.vitals;
   length VSTESTCD $8 VSTEST $40 VSORRESU $20;

   array __v {6} sysbp diabp pulse temp resp weight;
   array __c {6} $8 _temporary_
      ("SYSBP" "DIABP" "PULSE" "TEMP" "RESP" "WEIGHT");
   array __t {6} $40 _temporary_
      ("Systolic Blood Pressure" "Diastolic Blood Pressure" "Pulse Rate"
       "Temperature" "Respiratory Rate" "Weight");
   array __u {6} $20 _temporary_
      ("mmHg" "mmHg" "beats/min" "C" "breaths/min" "kg");

   do __i = 1 to 6;
      if not missing(__v{__i}) then do;
         VSTESTCD = __c{__i};
         VSTEST   = __t{__i};
         VSORRES  = put(__v{__i}, best.);
         VSSTRESN = __v{__i};
         VSORRESU = __u{__i};
         VSSTRESU = __u{__i};
         output;
      end;
   end;

   drop __i sysbp diabp pulse temp resp weight;
run;

data sdtm.vs;
   set work.vs_long;
   length STUDYID $20 DOMAIN $2 USUBJID $40 VISIT $40;

   STUDYID = "&studyid";
   DOMAIN  = "VS";
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));

   VISITNUM = visitnum;
   VISIT    = upcase(visit);
   VSDTC    = vsdtc;
   VSPOS    = upcase(vspos);
   VSBLFL   = "";

   keep STUDYID DOMAIN USUBJID VISITNUM VISIT VSTESTCD VSTEST
        VSORRES VSORRESU VSSTRESN VSSTRESU VSDTC VSPOS VSBLFL;
run;

proc sort data=sdtm.vs;
   by USUBJID VSTESTCD VISITNUM;
run;
