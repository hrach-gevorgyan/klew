/*****************************************************************************/
/* t_14_2_1_pfs.sas - Progression-Free Survival (BICR), Primary Analysis   */
/* ADAM.ADTTE (PARAMCD=PFS) -> t_14_2_1_pfs.rtf                            */
/* Stratified log-rank test and Cox model per SAP Section 3 - the          */
/* strata are the randomization strata, not a post-hoc choice.             */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.pfs_itt;
	merge adam.adtte (where=(paramcd = "PFS"))
	      adam.adsl (keep=usubjid saffl);
	by usubjid;
run;

%m_std_open(dest="output/tables/t_14_2_1_pfs.rtf", title1=%str(Table 14.2.1  Progression-Free Survival by BICR, Primary Definition (ITT Population)));

proc lifetest data=work.pfs_itt notable;
	time aval * cnsr(1);
	strata trt01p;
	ods output HomTests=work.logrank_pfs;
run;

proc phreg data=work.pfs_itt;
	model aval * cnsr(1) = trt01p;
	hazardratio trt01p;
	ods output HazardRatios=work.hr_pfs ParameterEstimates=work.hrest_pfs;
run;

proc report data=work.hr_pfs nowd;
	column description hazardratio hrlowercl hruppercl;
	define description / display "Comparison";
	define hazardratio / display "Hazard Ratio" format=8.3;
	define hrlowercl    / display "95% CI Lower" format=8.3;
	define hruppercl    / display "95% CI Upper" format=8.3;
run;

proc report data=work.logrank_pfs nowd;
	where test = "Log-Rank";
	column test chisq df probchisq;
	define test      / display "Test";
	define chisq     / display "Chi-Square" format=8.3;
	define df        / display "DF";
	define probchisq / display "p-value" format=pvalue6.4;
run;

%m_std_close;
