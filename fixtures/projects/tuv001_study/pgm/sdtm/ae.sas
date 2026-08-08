/*****************************************************************************/
/* ae.sas - Adverse Events                                                  */
/* RAW.AE + SDTM.DM (RFSTDTC) -> SDTM.AE                                    */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

proc sql;
	create table work.ae0 as
	select a.*, d.rfstdtc
	from raw.ae as a
	inner join sdtm.dm as d
	on a.subjid = d.siteid;
quit;

data sdtm.ae;
	set work.ae0;
	by subjid;

	length studyid $10 domain $2 usubjid $20 aeterm $200 aedecod $100
	       aesoc $100 aesev $30;
	studyid = "&studyid";
	domain  = "AE";
	usubjid = catx("-", studyid, subjid);

	aeterm  = verbatim;
	/* MedDRA coding, merged in from the coding vendor extract - kept as    */
	/* separate PT/SOC fields, never collapsed into one string. */
	aedecod = meddra_pt;
	aesoc   = meddra_soc;

	aestdtc = put(aestdat, is8601da.);
	if not missing(aeendat) then aeendtc = put(aeendat, is8601da.);

	aetoxgr = ctcaegr;
	select (ctcaegr);
		when (1) aesev = "MILD";
		when (2) aesev = "MODERATE";
		when (3,4) aesev = "SEVERE";
		when (5) aesev = "SEVERE";
		otherwise aesev = "";
	end;

	aeser = ifc(seriousfl = "Y", "Y", "N");
	aerel = ifc(relatedfl = "Y", "RELATED", "NOT RELATED");

	select (actioncd);
		when ("NONE") aeacn = "DOSE NOT CHANGED";
		when ("REDUCED") aeacn = "DOSE REDUCED";
		when ("INTERRUPTED") aeacn = "DRUG INTERRUPTED";
		when ("WITHDRAWN") aeacn = "DRUG WITHDRAWN";
		otherwise aeacn = "";
	end;

	select (outcomecd);
		when ("RESOLVED") aeout = "RECOVERED/RESOLVED";
		when ("RESOLVING") aeout = "RECOVERING/RESOLVING";
		when ("NOTRESOLVED") aeout = "NOT RECOVERED/NOT RESOLVED";
		when ("FATAL") aeout = "FATAL";
		otherwise aeout = "";
	end;

	/* Treatment-emergent: on or after first dose. A missing start date     */
	/* (partial date, day unknown) is not assumed emergent - TRTEMFL stays  */
	/* blank rather than guessing, and that gap is what SAFE-class rules    */
	/* exist to catch if a program guesses instead. */
	if not missing(aestdtc) and not missing(rfstdtc) then do;
		if aestdtc >= rfstdtc then trtemfl = "Y";
		else trtemfl = "N";
	end;

	aeseq + 1;
	if first.subjid then aeseq = 1;
run;
