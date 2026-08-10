/*****************************************************************************/
/* sv.sas - Subject Visits                                                  */
/* RAW.VISITS -> SDTM.SV                                                    */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.sv;
	set raw.visits;
	by subjid;

	length studyid $10 domain $2 usubjid $20 visit $30;
	studyid = "&studyid";
	domain  = "SV";
	usubjid = catx("-", studyid, subjid);

	svstdtc = put(visitdat, is8601da.);

	/* Visit number drives sort order everywhere downstream - screening is  */
	/* negative, cycles increment by 1, follow-up visits continue past the  */
	/* last on-treatment cycle rather than restarting at 1. */
	select (visitcd);
		when ("SCRN") do; visitnum = -1; visit = "Screening"; end;
		when ("SURV") do; visitnum = 900 + survnum; visit = catx(" ", "Survival Follow-Up", survnum); end;
		otherwise do; visitnum = cycnum; visit = catx(" ", "Cycle", cycnum, "Day 1"); end;
	end;

	svseq + 1;
	if first.subjid then svseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      visitnum = "Visit Number"
	      visit    = "Visit Name"
	      svstdtc  = "Start Date/Time of Visit"
	      svseq    = "Sequence Number";
run;
