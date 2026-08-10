/*****************************************************************************/
/* ti.sas - Trial Inclusion/Exclusion Criteria                             */
/* Hand-coded from Protocol Section 4.1/4.2, Version 2.0 (post-Amendment   */
/* 1) - IE08 is the criterion Amendment 1 added; earlier subjects were     */
/* screened without it, which is exactly what TSPARM AMEND (in TS) exists  */
/* to make visible rather than silently assumed.                          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.ti;
	length studyid $10 domain $2 ietestcd $8 iecat $12 ietest $200;
	studyid = "&studyid";
	domain  = "TI";

	iecat = "INCLUSION";
	ietestcd = "IN01"; ietest = "Age >=18 years at signing of informed consent"; output;
	ietestcd = "IN02"; ietest = "Histologically or cytologically confirmed NSCLC, Stage IIIB or IV"; output;
	ietestcd = "IN03"; ietest = "Radiographic progression on or after one prior platinum-based doublet"; output;
	ietestcd = "IN04"; ietest = "At least one measurable lesion per RECIST 1.1, not previously irradiated"; output;
	ietestcd = "IN05"; ietest = "ECOG performance status 0 or 1"; output;
	ietestcd = "IN06"; ietest = "Adequate hematologic, hepatic, and renal function"; output;
	ietestcd = "IN07"; ietest = "Life expectancy >=12 weeks"; output;
	ietestcd = "IN08"; ietest = "Willing and able to provide written informed consent"; output;

	iecat = "EXCLUSION";
	ietestcd = "EX01"; ietest = "More than one prior line of systemic therapy for advanced/metastatic disease"; output;
	ietestcd = "EX02"; ietest = "Prior treatment with an agent in the same mechanistic class as TUV"; output;
	ietestcd = "EX03"; ietest = "Untreated or symptomatic CNS metastases"; output;
	ietestcd = "EX04"; ietest = "Known EGFR-sensitizing mutation or ALK/ROS1 rearrangement without prior targeted therapy"; output;
	ietestcd = "EX05"; ietest = "Clinically significant cardiac disease within 6 months of screening"; output;
	ietestcd = "EX06"; ietest = "Uncontrolled intercurrent illness"; output;
	ietestcd = "EX07"; ietest = "Pregnant or breastfeeding"; output;
	ietestcd = "EX08"; ietest = "Any history of intracranial hemorrhage, regardless of CNS metastasis treatment status (Amendment 1)"; output;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      ietestcd = "Inclusion/Exclusion Criterion Short Name"
	      iecat    = "Inclusion/Exclusion Category"
	      ietest   = "Inclusion/Exclusion Criterion";
run;
