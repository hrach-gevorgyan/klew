/*****************************************************************************/
/* suppae.sas - Supplemental Qualifiers for AE                             */
/* RAW.AE (hospitalization fields) -> SDTM.SUPPAE                          */
/* Hospitalization is not a standard AE variable, so it lives here rather  */
/* than as an invented column on the parent domain.                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

/* AESEQ is not a RAW.AE column - it is assigned by position within        */
/* subject, the same way ae.sas assigns it. Numbering the full file here,  */
/* identically to ae.sas, before filtering to the hospitalization subset   */
/* is what keeps IDVARVAL pointing at the AE record it actually describes, */
/* rather than at some other row's sequence number. */
data work.ae_seq;
	set raw.ae;
	by subjid;
	aeseq + 1;
	if first.subjid then aeseq = 1;
run;

data work.hosp;
	set work.ae_seq (where=(not missing(hospfl)));
	by subjid;
run;

data sdtm.suppae;
	set work.hosp;
	by subjid;

	length studyid $10 rdomain $2 usubjid $20 idvar $8 idvarval $10 qnam $8
	       qlabel $40 qval $200;
	studyid = "&studyid";
	rdomain = "AE";
	usubjid = catx("-", studyid, subjid);
	idvar    = "AESEQ";
	idvarval = strip(put(aeseq, 8.));

	qnam   = "AEHOSP";
	qlabel = "Required Hospitalization";
	qval   = hospfl;
	output;

	if hospfl = "Y" then do;
		qnam   = "AEHOSPDT";
		qlabel = "Hospitalization Date";
		qval   = put(hospdat, is8601da.);
		output;
	end;

	label studyid  = "Study Identifier"
	      rdomain  = "Related Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      idvar    = "Identifying Variable"
	      idvarval = "Identifying Variable Value"
	      qnam     = "Qualifier Variable Name"
	      qlabel   = "Qualifier Variable Label"
	      qval     = "Data Value";
run;
