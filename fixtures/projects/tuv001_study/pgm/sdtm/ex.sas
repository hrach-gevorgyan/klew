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
	on e.subjid = d.subjid;
quit;

data sdtm.ex;
	set work.ex0;
	by subjid;

	length studyid $10 domain $2 usubjid $20 extrt $20;
	studyid = "&studyid";
	domain  = "EX";
	usubjid = catx("-", studyid, subjid);

	extrt = arm;
	exdose = dosetaken;
	exdosu = "mg";
	exdosfrq = "QD";
	/* One record per dose date (a single day's dosing, not a dated range),  */
	/* so EXSTDTC and EXENDTC are the same date. */
	exstdtc = put(dosedat, is8601da.);
	exendtc = exstdtc;

	/* A dose interruption is a zero-dose record on that cycle's date, not  */
	/* a missing row - the interruption itself is the fact worth keeping,   */
	/* and a missing row would read as "nothing happened" instead. */
	if adjcd = "INTERRUPTED" then exdose = 0;

	exseq + 1;
	if first.subjid then exseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      extrt    = "Name of Treatment"
	      exdose   = "Dose"
	      exdosu   = "Dose Units"
	      exdosfrq = "Dosing Frequency per Interval"
	      exstdtc  = "Start Date/Time of Treatment"
	      exendtc  = "End Date/Time of Treatment"
	      exseq    = "Sequence Number";
run;
