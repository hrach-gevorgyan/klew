/*****************************************************************************/
/* t_14_3_3_ae_grade.sas - Adverse Events by Maximum CTCAE Grade           */
/* ADAM.ADAE -> t_14_3_3_ae_grade.rtf                                       */
/* Each subject counted once, at their own worst grade for that PT - not   */
/* once per grade they ever experienced for it.                            */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.maxgrade as
	select usubjid, trt01p, aedecod, max(atoxgrn) as maxgr
	from adam.adae
	where trtemfl = "Y"
	group by usubjid, trt01p, aedecod;
quit;

proc freq data=work.maxgrade noprint;
	tables trt01p * aedecod * maxgr / out=work.grade_n outpct;
run;

%m_std_open(dest="output/tables/t_14_3_3_ae_grade.rtf", title1=%str(Table 14.3.3  Treatment-Emergent Adverse Events by Maximum CTCAE Grade (Safety Population)));

proc report data=work.grade_n nowd;
	column aedecod trt01p maxgr count pct_row;
	define aedecod / group "Preferred Term" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define maxgr    / group "Max Grade" format=$ctcaegrf.;
	define count    / display "n";
	define pct_row  / display "%" format=8.1;
run;

%m_std_close;
