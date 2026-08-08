%let dsmbpath = C:\Users\jchen\Documents\TUV001_interim;
libname dsmb "&dsmbpath";

options nonotes;
options missing="NA";

%include "\\corpshare\biostat\macros\std_header.sas";
%corp_audit_trail;

%include "pgm/config/study_setup.sas";

data work.ae_patch;
	set sdtm.ae;
	if usubjid = "TUV-001-0187-01" and aedecod = "NEUTROPENIA" then aetoxgr = "3";
run;

proc print data=work.ae_patch;
	format siteid $sitegrpf.;
	var usubjid siteid aedecod aetoxgr;
run;
