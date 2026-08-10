/*****************************************************************************/
/* tu.sas - Tumor Identification                                           */
/* RAW.TUMORID -> SDTM.TU                                                   */
/* One row per lesion, identified once at baseline - target and            */
/* non-target status is fixed at identification per RECIST 1.1 and does    */
/* not change at later assessments (TR carries the longitudinal            */
/* measurements against this fixed identity).                              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.tu;
	set raw.tumorid;
	by subjid lesionid;

	length studyid $10 domain $2 usubjid $20 tulinid $10 tuloc $40
	       tumethod $20 tueval $30;
	studyid = "&studyid";
	domain  = "TU";
	usubjid = catx("-", studyid, subjid);

	tulinid = lesionid;
	tuloc   = location;
	tucat   = ifc(targetfl = "Y", "TARGET", "NON-TARGET");
	tumethod = "CT SCAN";
	tueval  = "INVESTIGATOR";

	tudtc = put(idendat, is8601da.);

	tuseq + 1;
	if first.subjid then tuseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      tulinid  = "Tumor/Lesion Identifier"
	      tuloc    = "Location of the Lesion"
	      tucat    = "Category for Tumor Identification"
	      tumethod = "Method of Identification"
	      tueval   = "Evaluator"
	      tudtc    = "Date of Lesion Identification"
	      tuseq    = "Sequence Number";
run;
