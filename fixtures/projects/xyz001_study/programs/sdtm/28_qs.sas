/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 28_qs.sas
  Purpose  : Build the SDTM QS domain from the symptom-severity questionnaire.
  Inputs   : RAW.QUESTIONNAIRE, SDTM.DM
  Output   : SDTM.QS
  Author   : Statistical Programming
  Created  : 2023-06-26
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  The total score is only valid when at least eleven of the twelve items are
  answered; the twelfth is prorated. A total built over fewer items is left
  missing rather than scaled up, because a scaled score from eight items is
  not the instrument the protocol validated.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.questionnaire, minobs=1);

proc transpose data = raw.questionnaire out = work.qs_long (rename = (_name_ = qstestcd col1 = qsstresn));
   by subjid visitno qsdtc;
   var item01-item12;
run;

data work.qs_items;
   set work.qs_long;
   length QSTEST $60 QSCAT $40;
   QSCAT  = "SYMPTOM SEVERITY SCALE";
   QSTEST = catx(" ", "Item", substr(qstestcd, 5, 2), "Score");
   if not missing(qsstresn);
run;

/* Total, prorated over the answered items where at least eleven are present. */
proc sql;
   create table work.qs_total as
   select subjid, visitno, qsdtc,
          count(qsstresn)                       as _nitems,
          sum(qsstresn)                         as _sum,
          case when count(qsstresn) = 12 then sum(qsstresn)
               when count(qsstresn) = 11 then sum(qsstresn) * 12 / 11
               else . end                       as qsstresn
   from work.qs_items
   group by subjid, visitno, qsdtc;
quit;

data work.qs_total;
   set work.qs_total;
   length qstestcd $8 QSTEST $60 QSCAT $40;
   qstestcd = "SSSTOT";
   QSTEST   = "Symptom Severity Scale Total Score";
   QSCAT    = "SYMPTOM SEVERITY SCALE";
   drop _nitems _sum;
run;

data work.qs_all;
   set work.qs_items work.qs_total;
run;

proc sort data = work.qs_all;
   by subjid qsdtc qstestcd;
run;

data sdtm.qs;
   length STUDYID $8 DOMAIN $2 USUBJID $20 QSTESTCD $8 QSTEST $60
          QSCAT $40 QSORRES $20 QSSTRESC $20 QSBLFL $1 QSDTC $19 VISIT $40;

   merge work.qs_all (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "QS";
   QSTESTCD = upcase(qstestcd);
   QSORRES  = strip(put(qsstresn, best12.));
   QSSTRESC = QSORRES;
   QSSTRESN = qsstresn;
   QSDTC    = qsdtc;
   VISITNUM = visitno;
   VISIT    = put(visitno, avisitnf.);

   keep STUDYID DOMAIN USUBJID QSSEQ QSTESTCD QSTEST QSCAT QSORRES
        QSSTRESC QSSTRESN QSBLFL QSDTC VISIT VISITNUM;
run;
