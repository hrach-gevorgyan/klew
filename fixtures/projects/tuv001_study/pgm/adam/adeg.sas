/*****************************************************************************/
/* adeg.sas - ECG Analysis Dataset                                         */
/* SDTM.EG + ADAM.ADSL -> ADAM.ADEG                                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.adeg0;
	merge sdtm.eg (in=ineg)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl trtsdt);
	by usubjid;
	if ineg and insl and saffl = "Y";

	length paramcd $8 param $60;
	paramcd = egtestcd;
	param   = egtest;
	aval    = egstresn;
	adt     = input(egdtc, is8601da.);

	if paramcd = "QTCF" then do;
		if aval > 500 then qtcfcat = "> 500 msec";
		else if aval > 480 then qtcfcat = "> 480-500 msec";
		else if aval > 450 then qtcfcat = "> 450-480 msec";
		else qtcfcat = "<= 450 msec";
	end;
run;

proc sort data=work.adeg0; by usubjid paramcd adt; run;

data work.baseline;
	set work.adeg0;
	by usubjid paramcd adt;
	where adt <= trtsdt;
	if last.paramcd;
	base = aval;
	keep usubjid paramcd base;
run;

data adam.adeg;
	merge work.adeg0 work.baseline;
	by usubjid paramcd;

	if not missing(aval) and not missing(base) then chg = aval - base;

	label usubjid = "Unique Subject Identifier"
	      trt01p  = "Planned Treatment for Period 01"
	      trt01a  = "Actual Treatment for Period 01"
	      paramcd = "Parameter Code"
	      param   = "Parameter"
	      aval    = "Analysis Value"
	      adt     = "Analysis Date"
	      qtcfcat = "QTcF Category"
	      base    = "Baseline Value"
	      chg     = "Change from Baseline";
run;
