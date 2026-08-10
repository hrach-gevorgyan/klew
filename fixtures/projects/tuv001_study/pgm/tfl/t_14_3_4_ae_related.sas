/*****************************************************************************/
/* t_14_3_4_ae_related.sas - Treatment-Related Adverse Events              */
/* ADAM.ADAE -> t_14_3_4_ae_related.rtf                                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.subj_pt_rel as
	select distinct usubjid, trt01p, aedecod
	from adam.adae
	where trtemfl = "Y" and aerel = "RELATED";
quit;

proc freq data=work.subj_pt_rel noprint;
	tables trt01p * aedecod / out=work.pt_n_rel outpct;
run;

%m_std_open(dest="output/tables/t_14_3_4_ae_related.rtf", title1=%str(Table 14.3.4  Treatment-Related Adverse Events by Preferred Term (Safety Population)));

proc report data=work.pt_n_rel nowd;
	column aedecod trt01p count pct_row;
	define aedecod / group "Preferred Term" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define count    / display "n";
	define pct_row  / display "%" format=8.1;
run;

%m_std_close;
