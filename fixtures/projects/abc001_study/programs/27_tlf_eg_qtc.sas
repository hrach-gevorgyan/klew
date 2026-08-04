/*---------------------------------------------------------------------------
  27_tlf_eg_qtc.sas — Table 14.3.6, QTcF outliers.

  Produces : t_14_3_6_qtc.rtf
  Reads    : adam.adeg, adam.adsl
  Spec     : SAP section 10.4, shell 14.3.6

  Two independent blocks: absolute QTcF categories and change-from-baseline
  categories. A subject appears in both. The blocks are counted separately and
  stacked rather than crossed, because a cross-tabulation of the two would
  invite a reader to add across it, and those cells do not add.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adeg);

%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

data work.qtcf;
   set adam.adeg;
   where PARAMCD = "QTCF" and SAFFL = "Y" and not missing(AVISITN);
run;

/* Worst post-baseline value per subject, which is what an outlier table
   reports — not every visit at which a subject crossed. */
proc sql;
   create table work.worst_abs as
      select USUBJID, TRT01PN, max(AVAL) as AVAL
        from work.qtcf
       where AVISITN > 0
       group by USUBJID, TRT01PN;

   create table work.worst_chg as
      select USUBJID, TRT01PN, max(CHG) as CHG
        from work.qtcf
       where AVISITN > 0
       group by USUBJID, TRT01PN;
quit;

data work.abs_cat;
   set work.worst_abs;
   length CATEGORY $30 BLOCK $30;
   BLOCK = "Absolute QTcF";
   if      AVAL > 500 then CATEGORY = ">500 msec";
   else if AVAL > 480 then CATEGORY = ">480 - 500 msec";
   else if AVAL > 450 then CATEGORY = ">450 - 480 msec";
   else                    CATEGORY = "<=450 msec";
run;

data work.chg_cat;
   set work.worst_chg;
   length CATEGORY $30 BLOCK $30;
   BLOCK = "Change from baseline";
   if      CHG > 60 then CATEGORY = ">60 msec";
   else if CHG > 30 then CATEGORY = ">30 - 60 msec";
   else                  CATEGORY = "<=30 msec";
run;

data work.both;
   set work.abs_cat work.chg_cat;
run;

%cat_counts(data=work.both, var=CATEGORY, by=TRT01PN, denom=work.bign,
            out=work.qtc_counts);

proc sort data=work.qtc_counts;
   by BLOCK CATEGORY;
run;

%export_table(ds=work.qtc_counts,
              file=t_14_3_6_qtc,
              title2=%str(QTcF Interval Outliers),
              title3=%str(Worst Post-Baseline Value per Subject));
