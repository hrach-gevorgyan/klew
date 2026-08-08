/*****************************************************************************/
/* qc_adae.sas - Independent QC of ADAM.ADAE's population filter           */
/* SDTM.AE + ADAM.ADSL -> QC.ADAE, compared against ADAM.ADAE by count     */
/*                                                                          */
/* Scope: does ADAE carry every SDTM.AE record for a Safety subject and    */
/* nothing else - not a rebuild of every derived variable. `if inae and    */
/* insl and saffl = "Y"` in adae.sas is a single line, and a single line   */
/* is exactly the kind of filter that is easy to get right in one program  */
/* and wrong in the next.                                                  */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

proc sql;
	create table qc.adae as
	select a.usubjid, count(*) as n_expected
	from sdtm.ae as a
	inner join (select usubjid from adam.adsl where saffl = "Y") as s
	on a.usubjid = s.usubjid
	group by a.usubjid;
quit;

proc sql;
	create table work.actual as
	select usubjid, count(*) as n_actual
	from adam.adae
	group by usubjid;
quit;

proc sort data=qc.adae; by usubjid; run;
proc sort data=work.actual; by usubjid; run;

proc compare base=qc.adae compare=work.actual listall;
	id usubjid;
	var n_expected;
	with n_actual;
run;
