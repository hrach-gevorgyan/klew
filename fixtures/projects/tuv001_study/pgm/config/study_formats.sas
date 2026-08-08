/*****************************************************************************/
/* study_formats.sas                                                        */
/* Format catalog shared across SDTM, ADaM, and TFL programs.               */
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
		"PR" = "Partial Response"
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
