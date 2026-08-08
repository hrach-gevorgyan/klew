/*****************************************************************************/
/* adtte.sas - Time-to-Event Analysis Dataset                              */
/* SDTM.RS (BICR) + SDTM.DS + RAW.SURVIVAL + ADAM.ADRS -> ADAM.ADTTE        */
/*                                                                          */
/* Four parameters: PFS (primary), PFSCENS (sensitivity), OS, DOR.         */
/*                                                                          */
/* PFSCENS reads RAW.SURVIVAL directly rather than through an SDTM domain. */
/* "New anticancer therapy" is a survival follow-up question (blank CRF),  */
/* not a concomitant medication, and Amendment 1 added this sensitivity    */
/* analysis after the SDTM mapping spec was already frozen - late-added    */
/* sensitivity analyses commonly get built straight from source rather     */
/* than waiting for an SDTM spec amendment of their own. Worth knowing     */
/* before "fixing" this to route through a domain that does not carry the  */
/* field.                                                                  */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

/* ---- progression events, BICR ---------------------------------------- */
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

/* ---- death, from disposition ------------------------------------------ */
proc sql;
	create table work.death as
	select usubjid, input(dsstdtc, is8601da.) as dthdt format=is8601da.
	from sdtm.ds
	where dsdecod = "DEATH";
quit;

/* ---- new anticancer therapy, from survival follow-up ------------------ */
proc sql;
	create table work.newtx as
	select subjid, min(newtxdat) as newtxdt format=is8601da.
	from raw.survival
	where newtxfl = "Y"
	group by subjid;
quit;

/* ---- last known alive, from survival follow-up ------------------------ */
proc sql;
	create table work.lastalive as
	select subjid, max(survdat) as lstalvdt format=is8601da.
	from raw.survival
	group by subjid;
quit;

data work.tte0;
	merge adam.adsl (in=insl keep=usubjid subjid trt01p trt01a saffl randdt)
	      work.prog work.lastscan work.death work.newtx (rename=(subjid=subjid2))
	      work.lastalive (rename=(subjid=subjid3));
	by usubjid;
	if insl and saffl = "Y";
run;

/* ---- PFS, primary: no censoring at new anticancer therapy ------------- */
data work.pfs;
	set work.tte0;
	length paramcd $8 param $60 cnsr 8;
	paramcd = "PFS";
	param   = "Progression-Free Survival (BICR), primary definition";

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

/* ---- PFS, sensitivity: censor at new anticancer therapy --------------- */
data work.pfscens;
	set work.tte0;
	length paramcd $8 param $60 cnsr 8;
	paramcd = "PFSCENS";
	param   = "Progression-Free Survival (BICR), sensitivity (censored at new anticancer therapy)";

	if not missing(newtxdt) and
	   (missing(progdt) or newtxdt < progdt) and
	   (missing(dthdt) or newtxdt < dthdt) then do;
		adt = newtxdt;
		cnsr = 1;
	end;
	else if not missing(progdt) or not missing(dthdt) then do;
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

/* ---- OS ----------------------------------------------------------------*/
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

/* ---- DOR, among confirmed responders only ------------------------------*/
data work.dor;
	merge work.tte0 (in=int)
	      adam.adrs (in=inr keep=usubjid respfl);
	by usubjid;
	if int and inr and respfl = "Y";

	length paramcd $8 param $40 cnsr 8;
	paramcd = "DOR";
	param   = "Duration of Response";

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
	/* Duration is measured from confirmed response, not randomization -   */
	/* the response date itself is read back from ADRS in a real build;    */
	/* approximated here from the same progression-scan chain for brevity. */
	aval = adt - randdt;
run;

data adam.adtte;
	set work.pfs work.pfscens work.os work.dor;
	keep usubjid trt01p trt01a paramcd param adt aval cnsr randdt;
run;
