/*****************************************************************************/
/* tv.sas - Trial Visits                                                   */
/* Hand-coded from Protocol Section 6 - the planned visit structure, not   */
/* what actually happened per subject (that is SV).                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.tv;
	length studyid $10 domain $2 visitnum 8 visit $30 armcd $8;
	studyid = "&studyid";
	domain  = "TV";

	visitnum = -1;  visit = "Screening";           output;
	do cyc = 1 to 24;
		visitnum = cyc; visit = catx(" ", "Cycle", cyc, "Day 1"); output;
	end;
	visitnum = 100; visit = "End of Treatment";     output;
	visitnum = 101; visit = "Safety Follow-Up";     output;
	do surv = 1 to 20;
		visitnum = 900 + surv; visit = catx(" ", "Survival Follow-Up", surv); output;
	end;
	drop cyc surv;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      visitnum = "Visit Number"
	      visit    = "Visit Name"
	      armcd    = "Planned Arm Code";
run;
