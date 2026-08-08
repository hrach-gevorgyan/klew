%include "pgm/config/study_setup.sas";

proc freq data=sdtm.dm;
	tables siteid;
run;

title "Sites Query Status - As Of Today's Cut;

proc print data=sdtm.dm (obs=10);
	var usubjid siteid;
run;
