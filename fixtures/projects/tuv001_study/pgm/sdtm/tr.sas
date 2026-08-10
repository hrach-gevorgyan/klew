/*****************************************************************************/
/* tr.sas - Tumor Results                                                  */
/* RAW.TUMORMEAS (site) + RAW.BICR_TUMORMEAS (vendor) -> SDTM.TR            */
/*                                                                          */
/* Investigator and BICR measurements are stacked, distinguished only by   */
/* TREVAL - never merged into one row. Protocol Section 3 makes BICR the   */
/* primary analysis source and investigator a supportive comparison; a     */
/* dataset that picked one and discarded the other could not support that. */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.tr_inv;
	length treval $30;
	set raw.tumormeas;
	treval = "INVESTIGATOR";
run;

data work.tr_bicr;
	length treval $30;
	set raw.bicr_tumormeas;
	treval = "INDEPENDENT ASSESSOR";
run;

data sdtm.tr;
	set work.tr_inv work.tr_bicr;
	by subjid treval lesionid visitnum;

	length studyid $10 domain $2 usubjid $20 tulinid $10 trtestcd $8
	       trtest $40;
	studyid = "&studyid";
	domain  = "TR";
	usubjid = catx("-", studyid, subjid);

	tulinid  = lesionid;
	trtestcd = "DIAMETER";
	trtest   = "Diameter";
	trorres  = longdiam;
	trstresn = longdiam;
	trstresu = "mm";

	trdtc = put(measdat, is8601da.);

	trseq + 1;
	if first.subjid then trseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      tulinid  = "Tumor/Lesion Identifier"
	      trtestcd = "Tumor Result Test Short Name"
	      trtest   = "Tumor Result Test Name"
	      trorres  = "Result or Finding in Original Units"
	      trstresn = "Numeric Result/Finding in Standard Units"
	      trstresu = "Standard Units"
	      treval   = "Evaluator"
	      trdtc    = "Date of Tumor Result Measurement"
	      trseq    = "Sequence Number";
run;
