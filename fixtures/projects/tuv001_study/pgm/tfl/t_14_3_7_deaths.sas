/*****************************************************************************/
/* t_14_3_7_deaths.sas - Deaths                                            */
/* ADAM.ADSL + ADAM.ADAE -> t_14_3_7_deaths.rtf                            */
/* Death is reported from ADSL (DTHFL/DTHDT, the disposition-confirmed     */
/* fact), with the fatal AE term joined in only as supporting detail -     */
/* a subject can die without a fatal AE on file (e.g. progression),        */
/* and this table must not make it look like every death has one.         */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

proc sql;
	create table work.fatal_ae as
	select usubjid, aedecod as fataltrm
	from adam.adae
	where aeout = "FATAL";
quit;

data work.deaths;
	merge adam.adsl (in=insl where=(dthfl = "Y") keep=usubjid trt01p dthfl dthdt)
	      work.fatal_ae;
	by usubjid;
	if insl;
run;

ods rtf file="output/tables/t_14_3_7_deaths.rtf" style=journal;

title "Table 14.3.7  Deaths (Safety Population)";

proc report data=work.deaths nowd;
	column trt01p usubjid dthdt fataltrm;
	define trt01p  / group "Treatment" format=$trtf.;
	define usubjid / display "Subject";
	define dthdt    / display "Date of Death" format=date9.;
	define fataltrm / display "Fatal AE Term (if applicable)";
run;

ods rtf close;
title;
