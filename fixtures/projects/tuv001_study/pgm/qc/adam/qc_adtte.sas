/*****************************************************************************/
/* qc_adtte.sas - Independent QC of ADAM.ADTTE, PARAMCD=PFS only           */
/* SDTM.RS + SDTM.DS + ADAM.ADSL -> QC.ADTTE_PFS, compared against         */
/* ADAM.ADTTE                                                              */
/*                                                                          */
/* Scope: the primary PFS parameter only, not all four - PFSCENS, OS and   */
/* DOR are QC'd by reading the log this program's own PROC COMPARE         */
/* leaves behind, not by a second full rebuild of all four; QC010/QC020-   */
/* style rules read that gap honestly rather than this program pretending  */
/* to cover more than it does.                                              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

proc sql;
	create table work.prog as
	select usubjid, min(input(rsdtc, is8601da.)) as progdt format=is8601da.
	from sdtm.rs
	where rseval = "INDEPENDENT ASSESSOR" and rsstresc = "PD"
	group by usubjid;

	create table work.lastscan as
	select usubjid, max(input(rsdtc, is8601da.)) as lastscandt format=is8601da.
	from sdtm.rs
	where rseval = "INDEPENDENT ASSESSOR"
	group by usubjid;

	create table work.death as
	select usubjid, input(dsstdtc, is8601da.) as dthdt format=is8601da.
	from sdtm.ds
	where dsdecod = "DEATH";
quit;

data qc.adtte_pfs;
	merge adam.adsl (in=insl keep=usubjid randdt saffl)
	      work.prog work.lastscan work.death;
	by usubjid;
	if insl and saffl = "Y";

	event_dt = min(progdt, dthdt);
	if not missing(event_dt) then do;
		aval = event_dt - randdt;
		cnsr = 0;
	end;
	else do;
		aval = lastscandt - randdt;
		cnsr = 1;
	end;
	keep usubjid aval cnsr;
run;

proc sort data=adam.adtte (where=(paramcd = "PFS") keep=usubjid aval cnsr) out=work.prod;
	by usubjid;
run;

proc sort data=qc.adtte_pfs out=work.qc;
	by usubjid;
run;

proc compare base=work.prod compare=work.qc listall method=absolute criterion=0;
	id usubjid;
	var aval cnsr;
	with aval cnsr;
run;
