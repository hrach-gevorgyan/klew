/*****************************************************************************/
/* qc_adsl.sas - Independent QC of ADAM.ADSL population flags              */
/* SDTM.DM + SDTM.EX -> QC.ADSL, compared against ADAM.ADSL                */
/*                                                                          */
/* Scope: SAFFL and ITTFL only, not every ADSL variable - a targeted QC    */
/* of the two flags every other analysis dataset filters on, which is      */
/* where an error would propagate furthest.                                */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

proc sql;
	create table qc.adsl as
	select d.usubjid,
	       "Y" as ittfl length=1,
	       case when e.usubjid is not null then "Y" else "N" end as saffl length=1
	from sdtm.dm as d
	left join (select distinct usubjid from sdtm.ex) as e
	on d.usubjid = e.usubjid;
quit;

proc sort data=adam.adsl (keep=usubjid ittfl saffl) out=work.prod;
	by usubjid;
run;

proc sort data=qc.adsl out=work.qc;
	by usubjid;
run;

proc compare base=work.prod compare=work.qc listall;
	id usubjid;
	var ittfl saffl;
	with ittfl saffl;
run;
