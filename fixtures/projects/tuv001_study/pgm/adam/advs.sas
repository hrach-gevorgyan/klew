/*****************************************************************************/
/* advs.sas - Vital Signs Analysis Dataset                                 */
/* SDTM.VS + ADAM.ADSL -> ADAM.ADVS                                        */
/* Baseline is the last non-missing value on or before treatment start -   */
/* screening does not automatically win just because it is earliest.       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.advs0;
	merge sdtm.vs (in=invs)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl trtsdt);
	by usubjid;
	if invs and insl and saffl = "Y";

	length paramcd $8 param $40;
	paramcd = vstestcd;
	param   = vstest;
	aval    = vsstresn;
	adt     = input(vsdtc, is8601da.);
run;

proc sort data=work.advs0; by usubjid paramcd adt; run;

data work.baseline;
	set work.advs0;
	by usubjid paramcd adt;
	where adt <= trtsdt;
	if last.paramcd;
	base = aval;
	keep usubjid paramcd base;
run;

data adam.advs;
	merge work.advs0 work.baseline;
	by usubjid paramcd;

	if not missing(aval) and not missing(base) then chg = aval - base;
	abflfl = ifc(adt = trtsdt, "Y", "");

	label usubjid = "Unique Subject Identifier"
	      trt01p  = "Planned Treatment for Period 01"
	      trt01a  = "Actual Treatment for Period 01"
	      paramcd = "Parameter Code"
	      param   = "Parameter"
	      aval    = "Analysis Value"
	      adt     = "Analysis Date"
	      base    = "Baseline Value"
	      chg     = "Change from Baseline"
	      abflfl  = "Baseline Record Flag";
run;
