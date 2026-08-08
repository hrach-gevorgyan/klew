/*****************************************************************************/
/* v1_study_formats.sas - SUPERSEDED by pgm/config/study_formats.sas.       */
/*                                                                          */
/* Kept for the same reason as v1_adtte_preamend1.sas: a reviewer tracing   */
/* a table back through SAP versions should find what actually ran, not     */
/* just the current catalog. The only change since this version is         */
/* $rsf's "PR" label - QC caught "Partial Reponse" during SAP v2.0 review,  */
/* before any table used it, so nothing downstream was ever built on the    */
/* typo.                                                                   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

proc format;
	value $sexf
		"M" = "Male"
		"F" = "Female";

	value $trtf
		"TUV"     = "TUV 200 mg QD"
		"PLACEBO" = "Placebo";

	value $ecogf
		0 = "0 - Fully active"
		1 = "1 - Restricted in strenuous activity"
		2 = "2 - Ambulatory, capable of self-care"
		3 = "3 - Limited self-care"
		4 = "4 - Completely disabled";

	value $rsf
		"CR" = "Complete Response"
		"PR" = "Partial Reponse"
		"SD" = "Stable Disease"
		"PD" = "Progressive Disease"
		"NE" = "Not Evaluable";

	value $ctcaegrf
		1 = "Grade 1 - Mild"
		2 = "Grade 2 - Moderate"
		3 = "Grade 3 - Severe"
		4 = "Grade 4 - Life-threatening"
		5 = "Grade 5 - Death related to AE";
run;
