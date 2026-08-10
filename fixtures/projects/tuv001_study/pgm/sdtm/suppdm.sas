/*****************************************************************************/
/* suppdm.sas - Supplemental Qualifiers for DM                             */
/* RAW.DEMOG -> SDTM.SUPPDM                                                */
/* RACEOTH only: the free-text "specify" field collected when RACE is      */
/* answered OTHER. Everything else on the demography CRF page maps         */
/* directly onto a DM variable and needs no qualifier.                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.suppdm;
	set raw.demog (where=(race = "OTHER" and not missing(raceoth)));

	length studyid $10 rdomain $2 usubjid $20 idvar $8 idvarval $1
	       qnam $8 qlabel $40 qval $100 qorig $20 qeval $20;
	studyid  = "&studyid";
	rdomain  = "DM";
	usubjid  = catx("-", studyid, subjid);
	idvar    = "";
	idvarval = "";
	qnam     = "RACEOTH";
	qlabel   = "Race, Other";
	qval     = raceoth;
	qorig    = "CRF";

	label studyid  = "Study Identifier"
	      rdomain  = "Related Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      idvar    = "Identifying Variable"
	      idvarval = "Identifying Variable Value"
	      qnam     = "Qualifier Variable Name"
	      qlabel   = "Qualifier Variable Label"
	      qval     = "Data Value"
	      qorig    = "Origin";
run;
