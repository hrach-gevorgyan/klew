/*****************************************************************************/
/* qc_ex.sas - Independent QC of SDTM.EX's dose-interruption handling      */
/* RAW.EXPOSURE -> QC.EX, compared against SDTM.EX                         */
/*                                                                          */
/* Scope: EXDOSE only. An interruption is a zero-dose record, not a        */
/* missing one - ADSL's cumulative dose and safety population flag both    */
/* read this field, so a program that dropped interrupted cycles instead   */
/* of zero-filling them would under-count exposure without ever failing.   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

data qc.ex;
	set raw.exposure;
	length usubjid $20 exstdtc $10;
	usubjid = catx("-", "&studyid", subjid);
	exstdtc = put(dosedat, is8601da.);
	exdose = dosetaken;
	if adjcd = "INTERRUPTED" then exdose = 0;
run;

proc sort data=sdtm.ex (keep=usubjid exstdtc exdose) out=work.prod;
	by usubjid exstdtc;
run;

proc sort data=qc.ex (keep=usubjid exstdtc exdose) out=work.qc;
	by usubjid exstdtc;
run;

proc compare base=work.prod compare=work.qc listall;
	id usubjid exstdtc;
	var exdose;
	with exdose;
run;
