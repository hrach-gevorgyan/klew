/*---------------------------------------------------------------------------
  20_tlf_demog.sas - Table 14.1.1, demography and baseline characteristics.

  Produces : t_14_1_1_demog.rtf
  Reads    : adam.adsl
  Spec     : SAP section 9, shell 14.1.1

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adsl);

/* Denominators. Every percentage in this table divides by these. */
%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

data work.pop;
   set adam.adsl;
   where SAFFL = "Y";
run;

/*---------------------------------------------------------------------------
  Continuous characteristics.
  ---------------------------------------------------------------------------*/

%desc_stats(data=work.pop, var=AGE, by=TRT01PN, out=work.age_stats);

data work.age_rows;
   set work.age_stats;
   length ROWLABEL $60 STATLABEL $30 VALUE $24;
   ROWLABEL = "Age (years)";
   ORDER = 1;

   STATLABEL = "n";        VALUE = c_n;      SUBORDER = 1; output;
   STATLABEL = "Mean (SD)"; VALUE = c_mean;  SUBORDER = 2; output;
   STATLABEL = "Median";    VALUE = c_median; SUBORDER = 3; output;
   STATLABEL = "Q1, Q3";    VALUE = c_q;     SUBORDER = 4; output;
   STATLABEL = "Min, Max";  VALUE = c_range; SUBORDER = 5; output;

   keep TRT01PN ROWLABEL STATLABEL VALUE ORDER SUBORDER;
run;

/*---------------------------------------------------------------------------
  Categorical characteristics. Each is counted the same way, so the counting
  is done once over a stacked dataset rather than once per variable.
  ---------------------------------------------------------------------------*/

data work.cat_long;
   set work.pop;
   length ROWLABEL $60 CATVALUE $60;

   ROWLABEL = "Age group";  ORDER = 2; CATVALUE = AGEGR1;  CATORD = AGEGR1N;  output;
   ROWLABEL = "Sex";        ORDER = 3; CATVALUE = SEXGR1;  CATORD = SEXGR1N;  output;
   ROWLABEL = "Race";       ORDER = 4; CATVALUE = RACEGR1; CATORD = RACEGR1N; output;

   keep USUBJID TRT01PN ROWLABEL CATVALUE ORDER CATORD;
run;

proc freq data=work.cat_long noprint;
   tables TRT01PN * ORDER * ROWLABEL * CATORD * CATVALUE
        / out=work.cat_counts(drop=percent);
run;

proc sql;
   create table work.cat_rows as
      select a.TRT01PN, a.ROWLABEL, a.CATVALUE as STATLABEL,
             a.ORDER, a.CATORD as SUBORDER, a.COUNT, b.N as BIGN
        from work.cat_counts as a
        left join work.bign as b
          on a.TRT01PN = b.TRT01PN;
quit;

data work.cat_display;
   set work.cat_rows;
   length VALUE $24;
   %npct(n=COUNT, big=BIGN, out=VALUE);
   keep TRT01PN ROWLABEL STATLABEL VALUE ORDER SUBORDER;
run;

/*---------------------------------------------------------------------------
  Assemble and transpose to one column per treatment.
  ---------------------------------------------------------------------------*/

data work.all_rows;
   set work.age_rows work.cat_display;
run;

proc sort data=work.all_rows;
   by ORDER SUBORDER ROWLABEL STATLABEL TRT01PN;
run;

proc transpose data=work.all_rows out=work.demog_wide(drop=_name_)
     prefix=COL;
   by ORDER SUBORDER ROWLABEL STATLABEL;
   id TRT01PN;
   var VALUE;
run;

data work.t_demog;
   set work.demog_wide;
   length DISPLAY $60;
   by ORDER;
   if first.ORDER then DISPLAY = ROWLABEL;
   else DISPLAY = "";
   keep DISPLAY STATLABEL COL1 COL2 COL3;
run;

%export_table(ds=work.t_demog,
              file=t_14_1_1_demog,
              title2=Table 14.1.1,
              title3=Demography and Baseline Characteristics,
              pop=Safety Population);
