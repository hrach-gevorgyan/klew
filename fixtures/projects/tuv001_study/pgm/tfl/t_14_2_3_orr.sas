/*****************************************************************************/
/* t_14_2_3_orr.sas - Objective Response Rate (BICR)                       */
/* ADAM.ADRS -> t_14_2_3_orr.rtf                                            */
/* Cochran-Mantel-Haenszel stratified by randomization strata, per SAP     */
/* Section 3 - CMH, not a plain chi-square, since the comparison must      */
/* respect stratified randomization the same way the primary analysis does.*/
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.orr;
	merge adam.adrs (in=inr)
	      adam.adsl (keep=usubjid egfrstat);
	by usubjid;
	if inr;
run;

%m_std_open(dest="output/tables/t_14_2_3_orr.rtf", title1=%str(Table 14.2.3  Objective Response Rate (BICR, ITT Population)));

proc freq data=work.orr;
	tables egfrstat * trt01p * respfl / cmh noprint;
	ods output CMH=work.cmh;
run;

proc freq data=work.orr noprint;
	tables trt01p * respfl / out=work.orr_n outpct;
run;

proc report data=work.orr_n nowd;
	where respfl = "Y";
	column trt01p count pct_row;
	define trt01p / group "Treatment" format=$trtf.;
	define count   / display "Responders, n";
	define pct_row / display "ORR, %" format=8.1;
run;

proc report data=work.cmh nowd;
	where statistic = "Correlation";
	column statistic prob;
	define statistic / display "CMH Test";
	define prob       / display "p-value" format=pvalue6.4;
run;

%m_std_close;
