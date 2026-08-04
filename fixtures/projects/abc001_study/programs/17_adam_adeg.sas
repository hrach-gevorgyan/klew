/*---------------------------------------------------------------------------
  17_adam_adeg.sas — ADEG, ECG analysis dataset.

  Produces : adam.adeg
  Reads    : sdtm.eg, adam.adsl
  Spec     : ADaM-IG 1.3 (BDS), SAP section 9.6

  The central reader returns three replicates per timepoint; analysis uses
  their mean. Averaging happens here rather than in SDTM because it is a
  derivation, and it is done before baseline is picked so that baseline is the
  mean of the pre-dose replicates rather than one of them.

  QTcF categories follow ICH E14: absolute >450, >480, >500 and change from
  baseline >30, >60. The two are independent — a subject can be in a change
  category without ever crossing an absolute threshold — and the table reports
  both, so both are flagged here rather than derived in the table program.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_derive_shared.sas";

%assert_exists(ds=sdtm.eg);
%assert_exists(ds=adam.adsl);

proc sql;
   create table work.eg_mean as
      select STUDYID, USUBJID, VISITNUM, VISIT, EGTESTCD, EGTEST,
             EGSTRESU, min(EGDTC) as EGDTC,
             mean(EGSTRESN) as AVAL,
             count(EGSTRESN) as NREPS
        from sdtm.eg
       group by STUDYID, USUBJID, VISITNUM, VISIT, EGTESTCD, EGTEST, EGSTRESU;
quit;

%add_trt(data=work.eg_mean, out=work.eg_trt, adsl=adam.adsl);

data work.eg_param;
   set work.eg_trt;
   length PARAMCD $8 PARAM $80;

   PARAMCD = EGTESTCD;
   select (EGTESTCD);
      when ("QTCF") PARAM = "QTcF Interval (msec)";
      when ("QT")   PARAM = "QT Interval (msec)";
      when ("EGHR") PARAM = "Heart Rate (beats/min)";
      when ("PR")   PARAM = "PR Interval (msec)";
      otherwise     PARAM = catx(" ", strip(EGTEST), cats("(", strip(EGSTRESU), ")"));
   end;

   %dtc2dt(dtc=EGDTC, out=ADT);
   %studyday(refdt=TRTSDT, dt=ADT, out=ADY);

   %visit_window(ady=ADY, targets=%str(1 29 57 85), windows=%str(14 14 14 14),
                 avisitn=AVISITN, avisit=AVISIT);
run;

%derive_baseline(data=work.eg_param, out=work.eg_base, by=USUBJID PARAMCD);
%derive_chg(data=work.eg_base, out=work.eg_chg, aval=AVAL, base=BASE);

data adam.adeg;
   set work.eg_chg;
   length ANRIND $20 QTCAT $20 QTCHGCAT $20;

   /* ICH E14 absolute categories. Highest crossed wins, so the tests run
      from the top down. */
   if PARAMCD = "QTCF" and not missing(AVAL) then do;
      if      AVAL > 500 then QTCAT = ">500 msec";
      else if AVAL > 480 then QTCAT = ">480 - 500 msec";
      else if AVAL > 450 then QTCAT = ">450 - 480 msec";
      else                    QTCAT = "<=450 msec";
   end;

   /* Change categories, independent of the absolute ones. */
   if PARAMCD = "QTCF" and not missing(CHG) then do;
      if      CHG > 60 then QTCHGCAT = ">60 msec";
      else if CHG > 30 then QTCHGCAT = ">30 - 60 msec";
      else                  QTCHGCAT = "<=30 msec";
   end;

   if PARAMCD = "QTCF" and not missing(AVAL) then do;
      if AVAL > 450 then ANRIND = "HIGH";
      else               ANRIND = "NORMAL";
   end;
run;

%set_adam_labels(ds=adam.adeg);

proc sort data=adam.adeg;
   by USUBJID PARAMCD AVISITN;
run;
