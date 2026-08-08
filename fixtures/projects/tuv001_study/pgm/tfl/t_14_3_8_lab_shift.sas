/*****************************************************************************/
/* t_14_3_8_lab_shift.sas - Laboratory Shift Table (Baseline vs. Worst     */
/*                          On-Treatment Grade, ALT and Hemoglobin)        */
/* ADAM.ADLB -> t_14_3_8_lab_shift.rtf                                      */
/* Shift is baseline grade -> worst on-treatment grade, per subject - the  */
/* two ADLB parameters this table covers are exactly the two ATOXGR grades */
/* ADLB itself derives (see adlb.sas header), not a coincidence.           */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.worst as
	select usubjid, trt01p, paramcd, basegr, max(atoxgr) as worstgr
	from adam.adlb
	where paramcd in ("ALT", "HGB") and not missing(atoxgr)
	group by usubjid, trt01p, paramcd, basegr;
quit;

proc freq data=work.worst noprint;
	tables trt01p * paramcd * basegr * worstgr / out=work.shift_n;
run;

%m_std_open(dest="output/tables/t_14_3_8_lab_shift.rtf", title1=%str(Table 14.3.8  Laboratory Shift Table, Baseline to Worst On-Treatment CTCAE Grade (Safety Population)));

proc report data=work.shift_n nowd;
	column paramcd trt01p basegr worstgr count;
	define paramcd / group "Parameter" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define basegr   / group "Baseline Grade";
	define worstgr   / group "Worst On-Treatment Grade";
	define count      / display "n";
run;

%m_std_close;
