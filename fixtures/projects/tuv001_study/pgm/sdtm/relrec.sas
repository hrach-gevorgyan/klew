/*****************************************************************************/
/* relrec.sas - Related Records                                            */
/* SDTM.TU -> SDTM.RELREC                                                  */
/* Links each lesion identified in TU to its longitudinal measurements in   */
/* TR. TULINID is already shared between the two domains by construction    */
/* (see tr.sas) - RELREC formalizes that as a relationship record rather    */
/* than leaving a reviewer to infer it from a variable name the two         */
/* domains happen to agree on.                                             */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

proc sort data=sdtm.tu (keep=usubjid tulinid) out=work.lesions nodupkey;
	by usubjid tulinid;
run;

data sdtm.relrec;
	set work.lesions;
	by usubjid tulinid;

	length studyid $10 rdomain $2 usubjid $20 idvar $8 idvarval $10 relid $40;
	studyid = "&studyid";
	idvar   = "TULINID";
	idvarval = tulinid;
	relid   = catx("-", usubjid, tulinid);

	rdomain = "TU";
	output;
	rdomain = "TR";
	output;

	label studyid  = "Study Identifier"
	      rdomain  = "Related Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      idvar    = "Identifying Variable"
	      idvarval = "Identifying Variable Value"
	      relid    = "Relationship Identifier";
run;
