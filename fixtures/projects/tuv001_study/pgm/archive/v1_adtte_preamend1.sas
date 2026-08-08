/*****************************************************************************/
/* v1_adtte_preamend1.sas - SUPERSEDED by pgm/adam/adtte.sas.               */
/*                                                                          */
/* The version of ADTTE before Protocol Amendment 1 added the PFSCENS       */
/* sensitivity definition (see pgm/adam/adtte.sas's own header). Kept on    */
/* disk rather than deleted - the SAP v1.0 -> v2.0 change this reflects is  */
/* part of the study's audit trail, and a reviewer comparing SAP versions   */
/* should be able to find the program each one actually ran.                */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

proc sql;
	create table work.prog as
	select usubjid, min(input(rsdtc, is8601da.)) as progdt format=is8601da.
	from sdtm.rs
	where rseval = "INDEPENDENT ASSESSOR" and rsstresc = "PD"
	group by usubjid;
quit;

proc sql;
	create table work.lastscan as
	select usubjid, max(input(rsdtc, is8601da.)) as lastscandt format=is8601da.
	from sdtm.rs
	where rseval = "INDEPENDENT ASSESSOR"
	group by usubjid;
quit;

proc sql;
	create table work.death as
	select usubjid, input(dsstdtc, is8601da.) as dthdt format=is8601da.
	from sdtm.ds
	where dsdecod = "DEATH";
quit;

proc sql;
	create table work.lastalive as
	select subjid, max(survdat) as lstalvdt format=is8601da.
	from raw.survival
	group by subjid;
quit;

data work.tte0;
	merge adam.adsl (in=insl keep=usubjid subjid trt01p trt01a saffl randdt)
	      work.prog work.lastscan work.death
	      work.lastalive (rename=(subjid=subjid3));
	by usubjid;
	if insl and saffl = "Y";
run;

data work.pfs;
	set work.tte0;
	length paramcd $8 param $40 cnsr 8;
	paramcd = "PFS";
	param   = "Progression-Free Survival (BICR)";

	if not missing(progdt) or not missing(dthdt) then do;
		if not missing(progdt) and not missing(dthdt) then adt = min(progdt, dthdt);
		else if not missing(progdt) then adt = progdt;
		else adt = dthdt;
		cnsr = 0;
	end;
	else do;
		adt = lastscandt;
		cnsr = 1;
	end;
	aval = adt - randdt;
run;

data work.os;
	set work.tte0;
	length paramcd $8 param $20 cnsr 8;
	paramcd = "OS";
	param   = "Overall Survival";

	if not missing(dthdt) then do;
		adt = dthdt;
		cnsr = 0;
	end;
	else do;
		adt = lstalvdt;
		cnsr = 1;
	end;
	aval = adt - randdt;
run;

data work.adtte_v1;
	set work.pfs work.os;
	keep usubjid trt01p trt01a paramcd param adt aval cnsr randdt;
run;
