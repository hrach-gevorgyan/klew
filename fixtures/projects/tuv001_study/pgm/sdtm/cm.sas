/*****************************************************************************/
/* cm.sas - Concomitant Medications                                         */
/* RAW.CONMEDS -> SDTM.CM                                                   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.cm;
	set raw.conmeds;
	by subjid;

	length studyid $10 domain $2 usubjid $20 cmtrt $100 cmdecod $100;
	studyid = "&studyid";
	domain  = "CM";
	usubjid = catx("-", studyid, subjid);

	cmtrt   = cmterm;
	/* WHO-DD coding happens externally and is merged back in; the         */
	/* verbatim term is always kept alongside it, never overwritten.        */
	cmdecod = whodd_pt;

	cmstdtc = put(cmstdat, is8601da.);
	if not missing(cmendat) then cmendtc = put(cmendat, is8601da.);
	else cmongo = "Y";

	cmseq + 1;
	if first.subjid then cmseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      cmtrt    = "Reported Name of Drug, Med, or Therapy"
	      cmdecod  = "Standardized Medication Name"
	      cmstdtc  = "Start Date/Time of Medication"
	      cmendtc  = "End Date/Time of Medication"
	      cmongo   = "Ongoing Flag"
	      cmseq    = "Sequence Number";
run;
