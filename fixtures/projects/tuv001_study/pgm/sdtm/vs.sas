/*****************************************************************************/
/* vs.sas - Vital Signs                                                     */
/* RAW.VITALS -> SDTM.VS                                                    */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.vs_long;
	set raw.vitals;
	by subjid visitnum;

	length vstestcd $8 vstest $40;
	array tests{5} $8 _temporary_ ("SYSBP", "DIABP", "HR", "TEMP", "WEIGHT");
	array names{5} $40 _temporary_
		("Systolic Blood Pressure", "Diastolic Blood Pressure",
		 "Heart Rate", "Temperature", "Weight");
	array vals{5} sysbp diabp hr temp weight;
	array units{5} $10 _temporary_ ("mmHg", "mmHg", "beats/min", "C", "kg");

	do i = 1 to 5;
		vstestcd = tests{i};
		vstest   = names{i};
		vsorres  = vals{i};
		vsstresn = vals{i};
		vsstresu = units{i};
		output;
	end;
	drop i;
run;

data sdtm.vs;
	set work.vs_long;
	by subjid visitnum;

	length studyid $10 domain $2 usubjid $20;
	studyid = "&studyid";
	domain  = "VS";
	usubjid = catx("-", studyid, subjid);

	vsdtc = put(vitdat, is8601da.);

	vsseq + 1;
	if first.subjid then vsseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      vstestcd = "Vital Signs Test Short Name"
	      vstest   = "Vital Signs Test Name"
	      vsorres  = "Result or Finding in Original Units"
	      vsstresn = "Numeric Result/Finding in Standard Units"
	      vsstresu = "Standard Units"
	      vsdtc    = "Date/Time of Measurements"
	      vsseq    = "Sequence Number";
run;
