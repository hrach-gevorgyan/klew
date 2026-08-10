/*****************************************************************************/
/* t_14_2_4_dor.sas - Duration of Response (BICR)                          */
/* ADAM.ADTTE (PARAMCD=DOR) -> t_14_2_4_dor.rtf                            */
/* Among confirmed responders only - the population restriction lives in   */
/* ADRS/ADTTE already, so this table has no WHERE clause of its own to     */
/* get out of sync with that definition.                                   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.dor_bicr;
	set adam.adtte (where=(paramcd = "DOR"));
run;

%m_std_open(dest="output/tables/t_14_2_4_dor.rtf", title1=%str(Table 14.2.4  Duration of Response (BICR, Confirmed Responders)));

proc lifetest data=work.dor_bicr notable;
	time aval * cnsr(1);
	strata trt01p;
	ods output Quartiles=work.medians;
run;

proc report data=work.medians nowd;
	where percent = 50;
	column trt01p estimate lowerlimit upperlimit;
	define trt01p     / group "Treatment" format=$trtf.;
	define estimate    / display "Median DOR (months)" format=8.1;
	define lowerlimit  / display "95% CI Lower" format=8.1;
	define upperlimit  / display "95% CI Upper" format=8.1;
run;

%m_std_close;
