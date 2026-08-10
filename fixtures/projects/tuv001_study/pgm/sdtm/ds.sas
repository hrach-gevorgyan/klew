/*****************************************************************************/
/* ds.sas - Disposition                                                     */
/* RAW.DISPOSITION -> SDTM.DS                                               */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.ds;
	set raw.disposition;
	by subjid;

	length studyid $10 domain $2 usubjid $20 dsterm $200 dsdecod $60 dscat $40;
	studyid = "&studyid";
	domain  = "DS";
	usubjid = catx("-", studyid, subjid);

	dsstdtc = put(dsstdat, is8601da.);

	/* DSTERM is the verbatim term as reported; capture it before DSDECOD   */
	/* below overwrites the raw code with its standardized value. */
	dsterm = dsdecod;

	select (dsdecod);
		when ("PD")     do; dsdecod = "PROGRESSIVE DISEASE"; dscat = "DISPOSITION EVENT"; end;
		when ("AE")     do; dsdecod = "ADVERSE EVENT"; dscat = "DISPOSITION EVENT"; end;
		when ("WD")     do; dsdecod = "WITHDRAWAL BY SUBJECT"; dscat = "DISPOSITION EVENT"; end;
		when ("DEATH")  do; dsdecod = "DEATH"; dscat = "DISPOSITION EVENT"; end;
		when ("OTHER")  do; dsdecod = "OTHER"; dscat = "DISPOSITION EVENT"; end;
		otherwise dscat = "DISPOSITION EVENT";
	end;

	dsseq + 1;
	if first.subjid then dsseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      dsterm   = "Reported Term for the Disposition Event"
	      dsdecod  = "Standardized Disposition Term"
	      dscat    = "Category for Disposition Event"
	      dsstdtc  = "Start Date/Time of Disposition Event"
	      dsseq    = "Sequence Number";
run;
