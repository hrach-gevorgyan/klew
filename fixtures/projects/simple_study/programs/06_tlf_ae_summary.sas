/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 06_tlf_ae_summary.sas
  Purpose  : Summary of treatment-emergent adverse events by severity.
  Input    : ADAM.ADAE
  Output   : /data/study/output/t_ae_summary.rtf
  ----------------------------------------------------------------------*/

data adae_teae;
   set adam.adae;
   where trtemfl = "Y";
run;

proc freq data=adae_teae noprint;
   tables trt01p * aesev / out=ae_counts;
run;

proc sort data=ae_counts;
   by trt01p aesev;
run;

ods rtf file="/data/study/output/t_ae_summary.rtf";

title1 "Study ABC-001";
title2 "Treatment-Emergent Adverse Events by Maximum Severity";

proc report data=ae_counts nowd;
   column trt01p aesev count percent;
   define trt01p  / group   "Treatment";
   define aesev   / group   "Severity";
   define count   / display "n";
   define percent / display "%" format=5.1;
run;

ods rtf close;
title;
