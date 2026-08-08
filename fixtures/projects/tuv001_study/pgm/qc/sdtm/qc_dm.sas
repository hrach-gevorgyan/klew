/*****************************************************************************/
/* qc_dm.sas - Independent QC of SDTM.DM                                   */
/* RAW.DEMOG + RAW.RANDOM -> QC.DM, compared against SDTM.DM               */
/*                                                                          */
/* Written in PROC SQL rather than the production DATA step merge in       */
/* dm.sas - independent programming means a genuinely different approach,  */
/* not a copy of the same code checked against itself.                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

proc sql;
	create table qc.dm as
	select
		"&studyid" as studyid length=10,
		"DM" as domain length=2,
		catx("-", "&studyid", d.subjid) as usubjid length=20,
		d.subjid as siteid,
		intck("year", d.brthdat, r.randdat) -
			(month(r.randdat) < month(d.brthdat) or
			 (month(r.randdat) = month(d.brthdat) and day(r.randdat) < day(d.brthdat))) as age,
		"YEARS" as ageu length=10,
		r.trtarm as arm length=20,
		r.trtarm as actarm length=20,
		put(r.exstdat, is8601da.) as rfstdtc length=10,
		d.sex, d.race, d.ethnic, d.country
	from raw.demog as d
	inner join raw.random as r
	on d.subjid = r.subjid;
quit;

proc compare base=sdtm.dm compare=qc.dm listall method=absolute criterion=0;
	id usubjid;
	var age;
	with age;
run;

proc compare base=sdtm.dm compare=qc.dm listall;
	id usubjid;
	var sex race ethnic country arm rfstdtc;
	with sex race ethnic country arm rfstdtc;
run;
