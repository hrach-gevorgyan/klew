/*****************************************************************************/
/* f_14_2_2_km_os.sas - Kaplan-Meier Plot, Overall Survival                */
/* ADAM.ADTTE (PARAMCD=OS) -> f_14_2_2_km_os.rtf                           */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.km_os;
	set adam.adtte (where=(paramcd = "OS"));
run;

ods graphics on / reset width=6.5in height=4.5in imagefmt=png;
%m_std_open(dest="output/figures/f_14_2_2_km_os.rtf", title1=%str(Figure 14.2.2  Kaplan-Meier Plot of Overall Survival (ITT Population)));

proc lifetest data=work.km_os plots=survival(atrisk=0 to 30 by 3 failure=0);
	time aval * cnsr(1);
	strata trt01p / order=data;
run;

ods graphics off;
%m_std_close;
