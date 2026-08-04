/*---------------------------------------------------------------------------
  25_tlf_ae_sev.sas — Table 14.3.2, treatment-emergent adverse events by
  maximum severity.

  Produces : t_14_3_2_aesev.rtf
  Reads    : adam.adae, adam.adsl
  Spec     : SAP section 10.2, shell 14.3.2

  One row per subject per preferred term, at that subject's worst severity.
  Counting every event instead would report a subject who had mild nausea
  four times and severe nausea once in both the mild and the severe column,
  and the columns would then sum past the number of subjects.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adae);

%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

data work.teae;
   set adam.adae;
   where SAFFL = "Y" and TRTEMFL = "Y";

   /* Ordered so "worst" is a maximum rather than a string comparison, which
      would make MILD > SEVERE. */
   select (upcase(AESEV));
      when ("MILD")     SEVN = 1;
      when ("MODERATE") SEVN = 2;
      when ("SEVERE")   SEVN = 3;
      otherwise         SEVN = .;
   end;
run;

%worst_grade(by=%str(USUBJID AEDECOD), gradevar=SEVN, out=work.worst);

data work.worst_lab;
   set work.worst;
   length AESEVMAX $20;
   select (SEVN);
      when (1) AESEVMAX = "Mild";
      when (2) AESEVMAX = "Moderate";
      when (3) AESEVMAX = "Severe";
      otherwise AESEVMAX = "Missing";
   end;
run;

%cat_counts(data=work.worst_lab, var=AESEVMAX, by=TRT01PN, denom=work.bign,
            out=work.sev_counts);

proc sort data=work.sev_counts;
   by AEBODSYS AEDECOD AESEVMAX;
run;

%export_table(ds=work.sev_counts,
              file=t_14_3_2_aesev,
              title2=%str(Treatment-Emergent Adverse Events by Maximum Severity),
              title3=%str(System Organ Class and Preferred Term));
