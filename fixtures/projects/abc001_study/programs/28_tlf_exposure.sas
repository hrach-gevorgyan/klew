/*---------------------------------------------------------------------------
  28_tlf_exposure.sas — Table 14.1.3, extent of exposure.

  Produces : t_14_1_3_expo.rtf
  Reads    : adam.adex, adam.adsl
  Spec     : SAP section 10.1, shell 14.1.3

  Reads only the summary rows of ADEX. The interval rows are one per dosing
  period and averaging across them would give the mean interval length rather
  than the mean exposure, which for a subject with an interruption is a
  different and smaller number.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adex);

%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

data work.summary_rows;
   set adam.adex;
   where PARAMCD in ("EXDURTOT", "EXCUMDOS", "EXDOSINT") and SAFFL = "Y";
run;

%desc_stats(data=work.summary_rows, var=AVAL, by=%str(PARAMCD TRT01PN),
            out=work.expo_stats);

/* Duration bands. The continuous summary above answers "how much on
   average"; this answers "how many made it to twelve weeks", which is the
   question the safety review actually asks. */
data work.duration;
   set adam.adex;
   where PARAMCD = "EXDURTOT" and SAFFL = "Y";
   length DURCAT $30;
   if      AVAL >= 84 then DURCAT = ">= 12 weeks";
   else if AVAL >= 56 then DURCAT = "8 - <12 weeks";
   else if AVAL >= 28 then DURCAT = "4 - <8 weeks";
   else                    DURCAT = "< 4 weeks";
run;

%cat_counts(data=work.duration, var=DURCAT, by=TRT01PN, denom=work.bign,
            out=work.dur_counts);

data work.table;
   set work.expo_stats work.dur_counts;
run;

%export_table(ds=work.table,
              file=t_14_1_3_expo,
              title2=%str(Extent of Exposure),
              title3=%str(Safety Population));
