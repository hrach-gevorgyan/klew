/*****************************************************************************/
/* ts.sas - Trial Summary                                                  */
/* Hand-coded from the Protocol synopsis (both versions) - one row per     */
/* parameter, including AMEND so a reviewer can see the amendment          */
/* happened without opening the protocol PDF.                              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.ts0;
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
	tsparmcd = "SEXPOP"; tsparm = "Sex of Participants"; tsval = "BOTH"; output;
	tsparmcd = "AGEMIN"; tsparm = "Planned Minimum Age of Subjects"; tsval = "P18Y"; output;
	tsparmcd = "STOPRULE"; tsparm = "Study Stopping Rule";
		tsval = "One planned interim DSMB safety review; no formal efficacy stopping boundary"; output;
	/* 2:1 randomization (TUV:Placebo) per DESIGN.md - the quotient is the   */
	/* investigational-arm fraction of the total, 300/450. */
	tsparmcd = "RANDQT"; tsparm = "Randomization Quotient"; tsval = "0.667"; output;
run;

data sdtm.ts;
	set work.ts0;
	tsseq = _n_;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      tsparmcd = "Trial Summary Parameter Short Name"
	      tsparm   = "Trial Summary Parameter"
	      tsval    = "Parameter Value"
	      tsseq    = "Sequence Number";
run;
