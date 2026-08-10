/*****************************************************************************/
/* adlb.sas - Laboratory Analysis Dataset                                  */
/* SDTM.LB + ADAM.ADSL -> ADAM.ADLB                                        */
/* Same baseline convention as ADVS: last non-missing value on or before   */
/* treatment start. CTCAE grading is limited to the two parameters the     */
/* SAP's lab shift table (14.3.8) actually uses - ALT and hemoglobin -     */
/* rather than a grading rule guessed at for every lab, which would be a   */
/* clinical judgment this program has no business making unsupervised.     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.adlb0;
	merge sdtm.lb (in=inlb)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl trtsdt);
	by usubjid;
	if inlb and insl and saffl = "Y";

	length paramcd $8 param $40;
	paramcd = lbtestcd;
	param   = lbtest;
	aval    = lbstresn;
	adt     = input(lbdtc, is8601da.);

	/* CTCAE v5.0 grading, ALT and hemoglobin only - see header. */
	select (lbtestcd);
		when ("ALT") do;
			if aval > 20 * lbornrhi then atoxgr = 4;
			else if aval > 10 * lbornrhi then atoxgr = 3;
			else if aval > 5 * lbornrhi then atoxgr = 2;
			else if aval > lbornrhi then atoxgr = 1;
			else atoxgr = 0;
		end;
		when ("HGB") do;
			if aval < 6.5 then atoxgr = 4;
			else if aval < 8.0 then atoxgr = 3;
			else if aval < 10.0 then atoxgr = 2;
			else if aval < lbornrlo then atoxgr = 1;
			else atoxgr = 0;
		end;
		otherwise atoxgr = .;
	end;
run;

proc sort data=work.adlb0; by usubjid paramcd adt; run;

data work.baseline;
	set work.adlb0;
	by usubjid paramcd adt;
	where adt <= trtsdt;
	if last.paramcd;
	base = aval;
	basegr = atoxgr;
	keep usubjid paramcd base basegr;
run;

data adam.adlb;
	merge work.adlb0 work.baseline;
	by usubjid paramcd;

	if not missing(aval) and not missing(base) then chg = aval - base;

	label usubjid = "Unique Subject Identifier"
	      trt01p  = "Planned Treatment for Period 01"
	      trt01a  = "Actual Treatment for Period 01"
	      paramcd = "Parameter Code"
	      param   = "Parameter"
	      aval    = "Analysis Value"
	      adt     = "Analysis Date"
	      atoxgr  = "Analysis Toxicity Grade"
	      base    = "Baseline Value"
	      basegr  = "Baseline Toxicity Grade"
	      chg     = "Change from Baseline";
run;
