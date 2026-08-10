/*****************************************************************************/
/* ta.sas - Trial Arms                                                     */
/* Hand-coded from Protocol Section 3/5 - trial design domains describe    */
/* the protocol itself, not subject data, so there is no RAW input here.   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.ta;
	length studyid $10 domain $2 armcd $8 arm $20 taetord 8
	       etcd $10 element $20;
	studyid = "&studyid";
	domain  = "TA";

	do armcd_i = 1 to 2;
		if armcd_i = 1 then do; armcd = "TUV"; arm = "TUV 200 mg QD"; end;
		else do; armcd = "PLACEBO"; arm = "Placebo"; end;

		taetord = 1; etcd = "SCRN"; element = "Screening"; output;
		taetord = 2; etcd = "TRT";  element = "Treatment";  output;
		taetord = 3; etcd = "FU";   element = "Follow-Up";  output;
	end;
	drop armcd_i;

	label studyid = "Study Identifier"
	      domain  = "Domain Abbreviation"
	      armcd   = "Planned Arm Code"
	      arm     = "Description of Planned Arm"
	      taetord = "Order of Element within Arm"
	      etcd    = "Element Code"
	      element = "Description of Element";
run;
