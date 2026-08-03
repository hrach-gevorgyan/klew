%include "setup.sas";
%macro chkobs(ds=);
   %put NOTE: &ds &studyid;
%mend chkobs;
