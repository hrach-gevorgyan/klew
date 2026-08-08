/*****************************************************************************/
/* ts.sas - Trial Summary                                                  */
/* Hand-coded from the Protocol synopsis (both versions) - one row per     */
/* parameter, including AMEND so a reviewer can see the amendment          */
/* happened without opening the protocol PDF.                              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.ts;
	length studyid $10 domain $2 tsparmcd $8 tsparm $60 tsval $200;
	studyid = "&studyid";
	domain  = "TS";

	tsparmcd = "TITLE";  tsparm = "Trial Title"; tsval =
		"A Phase III Study of TUV Monotherapy vs. Placebo in Previously Treated Advanced NSCLC"; output;
	tsparmcd = "TPHASE"; tsparm = "Trial Phase Classification"; tsval = "PHASE III TRIAL"; output;
	tsparmcd = "INDIC";  tsparm = "Trial Indication"; tsval = "Non-Small Cell Lung Cancer"; output;
	tsparmcd = "ADDON";  tsparm = "Added on to Existing Treatments"; tsval = "N"; output;
	tsparmcd = "RANDOM"; tsparm = "Trial is Randomized"; tsval = "Y"; output;
	tsparmcd = "TBLIND"; tsparm = "Trial Blinding Schema"; tsval = "DOUBLE BLIND"; output;
	tsparmcd = "CURTRT"; tsparm = "Current Therapy or Treatment"; tsval = "TUV"; output;
	tsparmcd = "PLANSUB"; tsparm = "Planned Number of Subjects"; tsval = "450"; output;
	tsparmcd = "SSTDTC"; tsparm = "Trial Start Date"; tsval = "2024-04-01"; output;
	tsparmcd = "AMEND";  tsparm = "Amendment Identifier"; tsval = "1"; output;
	tsparmcd = "AMENDDT"; tsparm = "Amendment Date"; tsval = "2024-11-01"; output;
	tsparmcd = "AMENDREA"; tsparm = "Reason for Amendment"; tsval =
		"Safety-driven eligibility narrowing (intracranial hemorrhage exclusion) and PFS censoring rule update per current regulatory guidance"; output;
run;
