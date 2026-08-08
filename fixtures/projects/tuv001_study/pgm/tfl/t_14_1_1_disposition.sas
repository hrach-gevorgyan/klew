/*****************************************************************************/
/* t_14_1_1_disposition.sas - Subject Disposition                          */
/* ADAM.ADSL -> t_14_1_1_disposition.rtf                                    */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc freq data=adam.adsl noprint;
	tables trt01p * eosstt / out=work.eosstt_n;
	tables trt01p * dcsreas / out=work.dcsreas_n;
run;

%m_std_open(dest="output/tables/t_14_1_1_disposition.rtf", title1=%str(Table 14.1.1  Subject Disposition (ITT Population)));

proc report data=work.eosstt_n nowd;
	column trt01p eosstt count;
	define trt01p / group "Treatment" format=$trtf.;
	define eosstt / group "Status";
	define count  / display "n";
run;

proc report data=work.dcsreas_n nowd;
	column trt01p dcsreas count;
	define trt01p  / group "Treatment" format=$trtf.;
	define dcsreas / group "Reason for Discontinuation";
	define count   / display "n";
run;

%m_std_close;
