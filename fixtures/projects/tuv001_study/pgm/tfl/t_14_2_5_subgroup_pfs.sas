/*****************************************************************************/
/* t_14_2_5_subgroup_pfs.sas - PFS Subgroup Analysis (BICR)                */
/* ADAM.ADTTE (PARAMCD=PFS) + ADAM.ADSL -> t_14_2_5_subgroup_pfs.rtf       */
/* One unstratified Cox model per subgroup - each subgroup's hazard ratio  */
/* is descriptive, not a formal test, per SAP Section 3's multiplicity     */
/* scope (only PFS and OS are controlled; subgroups are supportive).       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.pfs_sub;
	merge adam.adtte (where=(paramcd = "PFS"))
	      adam.adsl (keep=usubjid age sex egfrstat);
	by usubjid;

	length agegrp $10;
	agegrp = ifc(age < 65, "< 65", ">= 65");
run;

%macro subgroup(var=, label=);
	proc phreg data=work.pfs_sub noprint;
		by &var;
		model aval * cnsr(1) = trt01p;
		hazardratio trt01p;
		ods output HazardRatios=work.hr_&var (rename=(&var=level));
	run;

	data work.hr_&var;
		length subgroup $30;
		set work.hr_&var;
		subgroup = "&label";
	run;
%mend subgroup;

%subgroup(var=agegrp, label=Age Group);
%subgroup(var=sex, label=Sex);
%subgroup(var=egfrstat, label=EGFR Status);

data work.all_subgroups;
	set work.hr_agegrp work.hr_sex work.hr_egfrstat;
run;

%m_std_open(dest="output/tables/t_14_2_5_subgroup_pfs.rtf", title1=%str(Table 14.2.5  Progression-Free Survival by Subgroup (BICR, ITT Population)));

proc report data=work.all_subgroups nowd;
	column subgroup level hazardratio hrlowercl hruppercl;
	define subgroup    / group "Subgroup";
	define level        / group "Level";
	define hazardratio / display "Hazard Ratio" format=8.3;
	define hrlowercl    / display "95% CI Lower" format=8.3;
	define hruppercl    / display "95% CI Upper" format=8.3;
run;

%m_std_close;
