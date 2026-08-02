/*----------------------------------------------------------------------------
  Program   : 05_tfl_ae_summary.sas
  Study     : ABC-001
  Purpose   : Summary of treatment-emergent adverse events by severity.
  Inputs    : ADAM.ADAE, ADAM.ADSL
  Outputs   : TFL/t_ae_summary.rtf
  Notes     : Denominator is the safety population, counted once from ADSL
              rather than from the AE data.
  ----------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/mac_standard_output.sas";

proc sql noprint;
   select count(distinct usubjid)
     into :n_safety trimmed
     from adam.adsl
    where saffl = "Y";
quit;

data work.teae;
   set adam.adae;
   where trtemfl = "Y";
run;

proc freq data=work.teae noprint;
   tables trt01p * aesev / out=work.ae_counts (drop=percent);
run;

/* Second read of ADAE is intentional: the counts above are per severity, this
   is the subject-level denominator per arm and cannot come from the same
   frequency table. */
proc sql;
   create table work.ae_subjects as
      select trt01p, count(distinct usubjid) as n_with_ae
        from work.teae
       group by trt01p;
quit;

data work.ae_table;
   merge work.ae_counts   (in=incount)
         work.ae_subjects (in=insubj);
   by trt01p;

   attrib pct length = 8 label = "Percent of Safety Population" format = 5.1;
   if &n_safety > 0 then pct = 100 * count / &n_safety;
run;

%macro ae_body;
   proc report data=work.ae_table nowd headline;
      column trt01p aesev count pct;
      define trt01p / group   "Treatment";
      define aesev  / group   "Severity";
      define count  / display "n";
      define pct    / display "%";
   run;
%mend ae_body;

%standard_output(report=ae_body, file=t_ae_summary,
                 title2=%str(Treatment-Emergent Adverse Events by Severity));
