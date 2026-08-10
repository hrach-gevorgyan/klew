/*****************************************************************************/
/* t_14_2_2_os.sas - Overall Survival                                      */
/* ADAM.ADTTE (PARAMCD=OS) -> t_14_2_2_os.rtf                              */
/* Tested only because PFS reached significance - SAP Section 4            */
/* hierarchical gate. This program does not re-implement that gate; it     */
/* runs the OS test unconditionally and the decision of whether the        */
/* result is the formal one or supportive lives in the CSR narrative,      */
/* not in code that would otherwise have to know the PFS p-value.          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.os_itt;
	set adam.adtte (where=(paramcd = "OS"));
run;

%m_std_open(dest="output/tables/t_14_2_2_os.rtf", title1=%str(Table 14.2.2  Overall Survival (ITT Population)));

proc lifetest data=work.os_itt notable;
	time aval * cnsr(1);
	strata trt01p;
	ods output HomTests=work.logrank_os;
run;

proc phreg data=work.os_itt;
	model aval * cnsr(1) = trt01p;
	hazardratio trt01p;
	ods output HazardRatios=work.hr_os;
run;

proc report data=work.hr_os nowd;
	column description hazardratio hrlowercl hruppercl;
	define description / display "Comparison";
	define hazardratio / display "Hazard Ratio" format=8.3;
	define hrlowercl    / display "95% CI Lower" format=8.3;
	define hruppercl    / display "95% CI Upper" format=8.3;
run;

%m_std_close;
