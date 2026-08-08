/*****************************************************************************/
/* f_14_2_1_km_pfs.sas - Kaplan-Meier Plot, PFS by BICR                    */
/* ADAM.ADTTE (PARAMCD=PFS) -> f_14_2_1_km_pfs.rtf (embedded figure)        */
/* ODS Graphics KM plot with number-at-risk table under the x-axis - the   */
/* convention every reviewer expects, not an unlabeled curve.               */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.pfs;
	set adam.adtte (where=(paramcd = "PFS"));
run;

ods graphics on / reset width=6.5in height=4.5in imagefmt=png;
ods rtf file="output/figures/f_14_2_1_km_pfs.rtf" style=journal;

title "Figure 14.2.1  Kaplan-Meier Plot of Progression-Free Survival by BICR (ITT Population)";

proc lifetest data=work.pfs plots=survival(atrisk=0 to 24 by 3 failure=0);
	time aval * cnsr(1);
	strata trt01p / order=data;
run;

ods rtf close;
ods graphics off;
title;
