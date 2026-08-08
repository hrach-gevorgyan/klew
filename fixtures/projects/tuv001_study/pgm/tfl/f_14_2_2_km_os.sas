/*****************************************************************************/
/* f_14_2_2_km_os.sas - Kaplan-Meier Plot, Overall Survival                */
/* ADAM.ADTTE (PARAMCD=OS) -> f_14_2_2_km_os.rtf                           */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.os;
	set adam.adtte (where=(paramcd = "OS"));
run;

ods graphics on / reset width=6.5in height=4.5in imagefmt=png;
ods rtf file="output/figures/f_14_2_2_km_os.rtf" style=journal;

title "Figure 14.2.2  Kaplan-Meier Plot of Overall Survival (ITT Population)";

proc lifetest data=work.os plots=survival(atrisk=0 to 30 by 3 failure=0);
	time aval * cnsr(1);
	strata trt01p / order=data;
run;

ods rtf close;
ods graphics off;
title;
