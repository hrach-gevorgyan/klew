/*****************************************************************************/
/* t_14_1_2_demog.sas - Demographics and Baseline Characteristics          */
/* ADAM.ADSL -> t_14_1_2_demog.rtf                                          */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc means data=adam.adsl noprint;
	where ittfl = "Y";
	class trt01p;
	var age;
	output out=work.age_stats mean=agemean std=agestd median=agemed n=agen;
run;

proc freq data=adam.adsl noprint;
	where ittfl = "Y";
	tables trt01p * sex / out=work.sex_n;
	tables trt01p * race / out=work.race_n;
	tables trt01p * egfrstat / out=work.egfr_n;
	tables trt01p * alkstat / out=work.alk_n;
	tables trt01p * smokstat / out=work.smok_n;
run;

%m_std_open(dest="output/tables/t_14_1_2_demog.rtf", title1=%str(Table 14.1.2  Demographics and Baseline Characteristics (ITT Population)));

proc report data=work.age_stats nowd;
	column trt01p agen agemean agestd agemed;
	define trt01p / group "Treatment" format=$trtf.;
	define agen    / display "n";
	define agemean / display "Mean" format=8.1;
	define agestd  / display "SD" format=8.2;
	define agemed  / display "Median" format=8.1;
run;

proc report data=work.sex_n nowd;
	column trt01p sex count;
	define trt01p / group "Treatment" format=$trtf.;
	define sex     / group "Sex" format=$sexf.;
	define count   / display "n";
run;

proc report data=work.egfr_n nowd;
	column trt01p egfrstat count;
	define trt01p  / group "Treatment" format=$trtf.;
	define egfrstat / group "EGFR Status";
	define count    / display "n";
run;

%m_std_close;
