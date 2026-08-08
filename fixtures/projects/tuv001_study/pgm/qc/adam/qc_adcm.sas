/*****************************************************************************/
/* qc_adcm.sas - QC of ADAM.ADCM.                                          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

libname qc "data/qc";

data qc.adcm;
	merge sdtm.cm (in=incm)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl trtsdt trtedt);
	by usubjid;
	if incm and insl and saffl = "Y";

	astdt = input(cmstdtc, is8601da.);
	if not missing(cmendtc) then aendt = input(cmendtc, is8601da.);

	if astdt >= trtsdt then onthfl = "Y";
	else onthfl = "N";
run;

proc sort data=adam.adcm (keep=usubjid onthfl) out=work.prod;
	by usubjid;
run;

proc sort data=qc.adcm (keep=usubjid onthfl) out=work.qc;
	by usubjid;
run;

proc compare base=work.prod compare=work.qc listall;
	id usubjid;
	var onthfl;
	with onthfl;
run;
