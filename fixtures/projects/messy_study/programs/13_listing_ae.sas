%include "macros/mstd_setup.sas";

data work.ae_listing;
   set adam.adae;
   if trtemfl = "Y";
   keep usubjid trt01p aedecod aebodsys aesev aeser aestdtc aeendtc;
run;

proc sort data=work.ae_listing;
   by trt01p usubjid aestdtc;
run;

proc sort data=work.ae_listing;
   by trt01p usubjid aestdtc;
run;

ods rtf file="C:\studies\abc001\output\l_ae_listing.rtf";
title1 "Study &studyid - Listing of Treatment-Emergent Adverse Events";

proc print data=work.ae_listing noobs label;
   var usubjid trt01p aedecod aesev aeser aestdtc aeendtc;
run;

ods rtf close;
title;
