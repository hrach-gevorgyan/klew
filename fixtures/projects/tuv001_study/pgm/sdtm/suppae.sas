/*****************************************************************************/
/* suppae.sas - Supplemental Qualifiers for AE                             */
/* RAW.AE (hospitalization fields) -> SDTM.SUPPAE                          */
/* Hospitalization is not a standard AE variable, so it lives here rather  */
/* than as an invented column on the parent domain.                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.hosp;
	set raw.ae (where=(not missing(hospfl)));
	by subjid;
run;

data sdtm.suppae;
	set work.hosp;
	by subjid;

	length studyid $10 rdomain $2 usubjid $20 idvar $8 qnam $8
	       qlabel $40 qval $200;
	studyid = "&studyid";
	rdomain = "AE";
	usubjid = catx("-", studyid, subjid);
	idvar   = "AESEQ";
	idvarval = aeseq;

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
run;
