/*****************************************************************************/
/* eg.sas - ECG                                                             */
/* RAW.ECG -> SDTM.EG                                                       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.eg_long;
	set raw.ecg;
	by subjid visitnum;

	length egtestcd $8 egtest $40;
	array tests{3} $8 _temporary_ ("HR", "QT", "QTCF");
	array names{3} $40 _temporary_
		("Heart Rate", "QT Interval", "QT Interval Corrected for Heart Rate by Fridericia's Formula");
	array vals{3} eghr egqt egqtcf;
	array units{3} $10 _temporary_ ("beats/min", "msec", "msec");

	do i = 1 to 3;
		egtestcd = tests{i};
		egtest   = names{i};
		egorres  = vals{i};
		egstresn = vals{i};
		egstresu = units{i};
		output;
	end;
	drop i;
run;

data sdtm.eg;
	set work.eg_long;
	by subjid visitnum;

	length studyid $10 domain $2 usubjid $20 egclsig $50;
	studyid = "&studyid";
	domain  = "EG";
	usubjid = catx("-", studyid, subjid);

	egdtc = put(ecgdat, is8601da.);
	egclsig = interp;

	egseq + 1;
	if first.subjid then egseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      egtestcd = "ECG Test Short Name"
	      egtest   = "ECG Test Name"
	      egorres  = "Result or Finding in Original Units"
	      egstresn = "Numeric Result/Finding in Standard Units"
	      egstresu = "Standard Units"
	      egclsig  = "Clinical Significance"
	      egdtc    = "Date/Time of ECG"
	      egseq    = "Sequence Number";
run;
