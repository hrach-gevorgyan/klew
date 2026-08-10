%let dsmbpath = C:\Users\jchen\Documents\TUV001_interim;
libname dsmb "&dsmbpath";

%include "pgm/config/study_setup.sas";

data work.ae_patch;
	set sdtm.ae;
	if usubjid = "TUV-001-0187-01" and aedecod = "NEUTROPENIA" then aetoxgr = "3";
run;

proc print data=work.ae_patch;
	var usubjid aedecod aetoxgr;
run;
