/*****************************************************************************/
/* t_14_1_4_popn.sas - Analysis Populations                                */
/* ADAM.ADSL -> t_14_1_4_popn.rtf                                           */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

proc freq data=adam.adsl noprint;
	tables trt01p * ittfl / out=work.itt_n;
	tables trt01p * saffl / out=work.saf_n;
run;

ods rtf file="output/tables/t_14_1_4_popn.rtf" style=journal;

title "Table 14.1.4  Analysis Populations";

proc report data=work.itt_n nowd;
	where ittfl = "Y";
	column trt01p count;
	define trt01p / group "Treatment" format=$trtf.;
	define count   / display "Intent-to-Treat, n";
run;

proc report data=work.saf_n nowd;
	where saffl = "Y";
	column trt01p count;
	define trt01p / group "Treatment" format=$trtf.;
	define count   / display "Safety, n";
run;

ods rtf close;
title;
