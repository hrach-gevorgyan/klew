/*****************************************************************************/
/* te.sas - Trial Elements                                                 */
/* Hand-coded from Protocol Section 3 - the three elements every arm       */
/* shares (blinding means the element sequence cannot differ by arm).      */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.te;
	length studyid $10 domain $2 etcd $10 element $20 tedur $10;
	studyid = "&studyid";
	domain  = "TE";

	etcd = "SCRN"; element = "Screening"; tedur = "P28D";  output;
	etcd = "TRT";  element = "Treatment"; tedur = "";      output;
	etcd = "FU";   element = "Follow-Up"; tedur = "";      output;

	label studyid = "Study Identifier"
	      domain  = "Domain Abbreviation"
	      etcd    = "Element Code"
	      element = "Description of Element"
	      tedur   = "Planned Duration of Element";
run;
