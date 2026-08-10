/*****************************************************************************/
/* sc.sas - Subject Characteristics                                        */
/* RAW.DISEASEHX -> SDTM.SC                                                 */
/* Baseline biomarker status and smoking history - not derived elsewhere,   */
/* and needed by ADSL for the near-miss inclusion/exclusion checks         */
/* (EGFR/ALK-positive subjects are only eligible if pretreated with the    */
/* corresponding targeted therapy - Protocol Section 4.2 item 4).          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.sc_long;
	set raw.diseasehx;

	length sctestcd $8 sctest $40 scorres $40;
	array tests{3} $8 _temporary_ ("EGFRSTAT", "ALKSTAT", "SMOKSTAT");
	array names{3} $40 _temporary_
		("EGFR Mutation Status", "ALK Rearrangement Status", "Smoking Status");
	array vals{3} $40 egfrstat alkstat smokstat;

	do i = 1 to 3;
		sctestcd = tests{i};
		sctest   = names{i};
		scorres  = vals{i};
		scseq    = i;
		output;
	end;
	drop i;
run;

data sdtm.sc;
	set work.sc_long;

	length studyid $10 domain $2 usubjid $20;
	studyid = "&studyid";
	domain  = "SC";
	usubjid = catx("-", studyid, subjid);

	scdtc = put(dxdat, is8601da.);

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      sctestcd = "Subject Characteristic Short Name"
	      sctest   = "Subject Characteristic Test Name"
	      scorres  = "Result or Finding in Original Units"
	      scdtc    = "Date/Time of Collection"
	      scseq    = "Sequence Number";
run;
