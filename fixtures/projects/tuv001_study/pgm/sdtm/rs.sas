/*****************************************************************************/
/* rs.sas - Disease Response                                               */
/* RAW.RESPONSE (site) + RAW.BICR_RESPONSE (vendor) -> SDTM.RS              */
/* Same investigator/BICR stacking as TR, and for the same reason: the     */
/* primary PFS/ORR analysis reads BICR only, and nothing here should make  */
/* that a guess by merging the two assessors into one row.                 */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.rs_inv;
	set raw.response;
	rseval = "INVESTIGATOR";
run;

data work.rs_bicr;
	set raw.bicr_response;
	rseval = "INDEPENDENT ASSESSOR";
run;

data sdtm.rs;
	set work.rs_inv work.rs_bicr;
	by subjid rseval visitnum;

	length studyid $10 domain $2 usubjid $20 rstestcd $8 rstest $40
	       rsorres $4;
	studyid = "&studyid";
	domain  = "RS";
	usubjid = catx("-", studyid, subjid);

	rstestcd = "OVRLRESP";
	rstest   = "Overall Response";
	rsorres  = overallresp;
	rsstresc = overallresp;

	rsdtc = put(assessdat, is8601da.);

	rsseq + 1;
	if first.subjid then rsseq = 1;
run;
