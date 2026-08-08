/*****************************************************************************/
/* t_14_3_9_vs_summary.sas - Vital Signs Summary                           */
/* ADAM.ADVS -> t_14_3_9_vs_summary.rtf                                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

proc means data=adam.advs noprint;
	class trt01p paramcd;
	var aval chg;
	output out=work.vs_stats (where=(_type_ = 3)) n=n mean=mean std=std;
run;

ods rtf file="output/tables/t_14_3_9_vs_summary.rtf" style=journal;

title "Table 14.3.9  Vital Signs Summary (Safety Population)";

proc report data=work.vs_stats nowd;
	column paramcd trt01p n mean std;
	define paramcd / group "Parameter" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define n        / display "n";
	define mean      / display "Mean" format=8.2;
	define std        / display "SD" format=8.3;
run;

ods rtf close;
title;
