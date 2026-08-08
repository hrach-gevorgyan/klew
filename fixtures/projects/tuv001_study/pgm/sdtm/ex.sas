/*****************************************************************************/
/* ex.sas - Exposure                                                        */
/* RAW.EXPOSURE + SDTM.DM (for ARM) -> SDTM.EX                              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

proc sql;
	create table work.ex0 as
	select e.*, d.arm
	from raw.exposure as e
	inner join sdtm.dm as d
	on e.subjid = d.siteid;
quit;

data sdtm.ex;
	set work.ex0;

	length studyid $10 domain $2 usubjid $20 extrt $20;
	studyid = "&studyid";
	domain  = "EX";
	usubjid = catx("-", studyid, subjid);

	extrt = arm;
	exdose = dosetaken;
	exdosu = "mg";
	exdosfrq = "QD";
	exstdtc = put(dosedat, is8601da.);

	/* A dose interruption is a zero-dose record on that cycle's date, not  */
	/* a missing row - the interruption itself is the fact worth keeping,   */
	/* and a missing row would read as "nothing happened" instead. */
	if adjcd = "INTERRUPTED" then exdose = 0;
run;
