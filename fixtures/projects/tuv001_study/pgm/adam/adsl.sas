/*****************************************************************************/
/* adsl.sas - Subject-Level Analysis Dataset                               */
/* SDTM.DM + SDTM.EX + SDTM.DS + SDTM.SC -> ADAM.ADSL                       */
/* Every other ADaM dataset merges this one in for population flags and    */
/* treatment group - it is built first and changes to it are the highest-  */
/* risk kind, since every downstream dataset inherits them silently.       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

/* First and last dose dates, and cumulative dose, from EX. A subject with */
/* no EX record never took study drug and is excluded from Safety by      */
/* construction (SAFFL below), not by a separate exclusion list to keep in */
/* sync. */
proc sql;
	create table work.exsum as
	select usubjid,
	       min(input(exstdtc, is8601da.)) as trtsdt format=is8601da.,
	       max(input(exstdtc, is8601da.)) as trtedt format=is8601da.,
	       sum(exdose)  as cumdose
	from sdtm.ex
	group by usubjid;
quit;

proc sql;
	create table work.scwide as
	select usubjid,
	       max(case when sctestcd = "EGFRSTAT" then scorres else "" end) as egfrstat length=40,
	       max(case when sctestcd = "ALKSTAT"  then scorres else "" end) as alkstat  length=40,
	       max(case when sctestcd = "SMOKSTAT" then scorres else "" end) as smokstat length=40
	from sdtm.sc
	group by usubjid;
quit;

data work.adsl0;
	merge sdtm.dm (in=indm)
	      work.exsum (in=inex)
	      work.scwide
	      sdtm.ds (where=(dscat = "DISPOSITION EVENT") keep=usubjid dsdecod dsstdtc
	               rename=(dsdecod=dcsreas dsstdtc=eosdt));
	by usubjid;
	if indm;

	length trt01p trt01a $20;
	trt01p = arm;
	trt01a = ifc(inex, arm, "");

	saffl = ifc(inex, "Y", "N");
	ittfl = "Y";

	randdt = input(rfstdtc, is8601da.);

	if not missing(eosdt) then eosstt = ifc(dcsreas = "COMPLETED", "COMPLETED", "DISCONTINUED");
	else eosstt = "ONGOING";

	if dthfl = "Y" then dthdt = input(dthdtc, is8601da.);
run;

data adam.adsl;
	set work.adsl0 (keep=studyid usubjid siteid subjid trt01p trt01a
	                      saffl ittfl age ageu sex race ethnic country
	                      egfrstat alkstat smokstat randdt trtsdt trtedt
	                      cumdose eosstt dcsreas eosdt dthfl dthdt);

	label studyid  = "Study Identifier"
	      usubjid  = "Unique Subject Identifier"
	      siteid   = "Study Site Identifier"
	      subjid   = "Subject Identifier for the Study"
	      trt01p   = "Planned Treatment for Period 01"
	      trt01a   = "Actual Treatment for Period 01"
	      saffl    = "Safety Population Flag"
	      ittfl    = "Intent-To-Treat Population Flag"
	      age      = "Age"
	      ageu     = "Age Units"
	      sex      = "Sex"
	      race     = "Race"
	      ethnic   = "Ethnicity"
	      country  = "Country"
	      egfrstat = "EGFR Mutation Status"
	      alkstat  = "ALK Rearrangement Status"
	      smokstat = "Smoking Status"
	      randdt   = "Date of Randomization"
	      trtsdt   = "Date of First Exposure to Treatment"
	      trtedt   = "Date of Last Exposure to Treatment"
	      cumdose  = "Cumulative Dose"
	      eosstt   = "End of Study Status"
	      dcsreas  = "Reason for Discontinuation from Study"
	      eosdt    = "End of Study Date"
	      dthfl    = "Subject Death Flag"
	      dthdt    = "Date of Death";
run;
