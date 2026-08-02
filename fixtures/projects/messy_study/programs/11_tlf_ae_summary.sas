%include "macros/mstd_setup.sas";
%include "macros/m_export_rtf.sas";

proc sql noprint;
   select count(distinct usubjid) into :n_saf trimmed
     from adam.adsl
    where saffl = "Y";
quit;

data work.teae;
   set adam.adae;
   if trtemfl = "Y";
run;

proc freq data=work.teae noprint;
   tables trt01p * aebodsys * aedecod / out=work.ae_counts (drop=percent);
run;

proc sort data=work.ae_counts;
   by trt01p aebodsys descending count;
run;

data work.ae_table;
   set work.ae_counts;
   length pct 8;
   pct = 100 * count / &n_saf;
run;

%export_rtf(ds=work.ae_table, file=t_ae_summary, title2=Treatment-Emergent Adverse Events by System Organ Class);
