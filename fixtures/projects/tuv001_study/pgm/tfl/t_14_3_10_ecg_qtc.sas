/*****************************************************************************/
/* t_14_3_10_ecg_qtc.sas - ECG / QTc Summary                               */
/* ADAM.ADEG -> t_14_3_10_ecg_qtc.rtf                                       */
/* QTCFCAT is a categorical shift table (the clinically actionable view);  */
/* the continuous QTcF change-from-baseline is summarized separately -     */
/* the same value is never forced into both a category and a mean in the   */
/* same cell, which is how a QTc table quietly becomes unreadable.         */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.qtcf;
	set adam.adeg (where=(paramcd = "QTCF"));
run;

proc freq data=work.qtcf noprint;
	tables trt01p * qtcfcat / out=work.cat_n outpct;
run;

proc means data=work.qtcf noprint;
	class trt01p;
	var chg;
	output out=work.chg_stats (where=(_type_ = 1)) n=n mean=mean std=std;
run;

%m_std_open(dest="output/tables/t_14_3_10_ecg_qtc.rtf", title1=%str(Table 14.3.10  QTcF Categorical Shift and Change from Baseline (Safety Population)));

proc report data=work.cat_n nowd;
	column trt01p qtcfcat count pct_row;
	define trt01p / group "Treatment" format=$trtf.;
	define qtcfcat / group "Post-Baseline QTcF Category";
	define count    / display "n";
	define pct_row  / display "%" format=8.1;
run;

proc report data=work.chg_stats nowd;
	column trt01p n mean std;
	define trt01p / group "Treatment" format=$trtf.;
	define n        / display "n";
	define mean      / display "Mean Change (msec)" format=8.2;
	define std        / display "SD" format=8.3;
run;

%m_std_close;
