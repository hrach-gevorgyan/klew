/*****************************************************************************/
/* qc_ae.sas - Independent QC of SDTM.AE's treatment-emergent flag         */
/* RAW.AE + SDTM.DM -> QC.AE, compared against SDTM.AE                     */
/*                                                                          */
/* Scope: TRTEMFL only, not every AE variable - it is the one field every  */
/* safety table filters on, and it is derived by comparing two dates       */
/* rather than carried straight from the raw extract, which is exactly     */
/* the kind of step a second pair of eyes is for.                          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

proc sql;
	create table work.ae0 as
	select a.*, d.rfstdtc
	from raw.ae as a
	inner join sdtm.dm as d
	on a.subjid = d.subjid;
quit;

proc sort data=work.ae0; by subjid; run;

data qc.ae;
	set work.ae0;
	by subjid;

	length usubjid $20 trtemfl $1;
	usubjid = catx("-", "&studyid", subjid);
	astdtc = put(aestdat, is8601da.);

	if not missing(astdtc) and not missing(rfstdtc) then do;
		if astdtc >= rfstdtc then trtemfl = "Y";
		else trtemfl = "N";
	end;

	aeseq + 1;
	if first.subjid then aeseq = 1;
run;

proc sort data=sdtm.ae (keep=usubjid aeseq trtemfl) out=work.prod;
	by usubjid aeseq;
run;

proc sort data=qc.ae (keep=usubjid aeseq trtemfl) out=work.qc;
	by usubjid aeseq;
run;

proc compare base=work.prod compare=work.qc listall;
	id usubjid aeseq;
	var trtemfl;
	with trtemfl;
run;
