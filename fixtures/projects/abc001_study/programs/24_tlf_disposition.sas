/*---------------------------------------------------------------------------
  24_tlf_disposition.sas — Table 14.1.1, subject disposition.

  Produces : t_14_1_1_disp.rtf
  Reads    : adam.addisc, adam.adsl
  Spec     : SAP section 10.1, shell 14.1.1

  The first table in every submission and the one most often wrong, because
  its denominators differ by row: screened counts everyone, randomised counts
  the randomised, and the completion percentages are of the treated. A single
  big-N here would be wrong for two of the three blocks.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.addisc);

%bigN(ds=adam.adsl, where=%str(ITTFL = "Y"), trtvar=TRT01PN, out=work.bign_itt);
%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign_saf);

proc sql;
   create table work.screened as
      select count(distinct USUBJID) as COUNT
        from adam.addisc;
quit;

data work.row_screened;
   set work.screened;
   length ROWLABEL $80 COL1 $20;
   ROWLABEL = "Subjects screened";
   COL1     = put(COUNT, 3.);
   ORDER    = 1;
run;

proc sql;
   create table work.notrand as
      select count(distinct USUBJID) as COUNT
        from adam.addisc
       where DISPGRP = "Not randomised";
quit;

data work.row_notrand;
   set work.notrand;
   length ROWLABEL $80 COL1 $20;
   ROWLABEL = "  Screen failures";
   COL1     = put(COUNT, 3.);
   ORDER    = 2;
run;

%cat_counts(data=adam.addisc, var=AVALC, by=TRT01PN, denom=work.bign_saf,
            out=work.disp_counts);

data work.disp_rows;
   set work.disp_counts;
   length ROWLABEL $80;
   ROWLABEL = catx(" ", "  ", propcase(strip(AVALC)));
   ORDER    = 10 + _n_;
run;

data work.table;
   set work.row_screened work.row_notrand work.disp_rows;
   by ORDER;
run;

proc sort data=work.table;
   by ORDER;
run;

%export_table(ds=work.table,
              file=t_14_1_1_disp,
              title2=Subject Disposition,
              title3=%str(All Screened Subjects),
              pop=All Screened Subjects);
