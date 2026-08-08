/*****************************************************************************/
/* t_14_3_2_ae_socpt.sas - Adverse Events by System Organ Class and        */
/*                         Preferred Term                                  */
/* ADAM.ADAE -> t_14_3_2_ae_socpt.rtf                                       */
/* Subject-level counts (n, %), not event counts - one subject reporting   */
/* the same PT three times is one subject in this table, per standard      */
/* AE reporting convention.                                                 */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.subj_pt as
	select distinct usubjid, trt01p, aesoc, aedecod
	from adam.adae
	where trtemfl = "Y";
quit;

proc freq data=work.subj_pt noprint;
	tables trt01p * aesoc * aedecod / out=work.pt_n outpct;
run;

%m_std_open(dest="output/tables/t_14_3_2_ae_socpt.rtf", title1=%str(Table 14.3.2  Treatment-Emergent Adverse Events by SOC and Preferred Term (Safety Population)));

proc report data=work.pt_n nowd;
	column aesoc aedecod trt01p count pct_row;
	define aesoc   / group "System Organ Class" order=data;
	define aedecod / group "Preferred Term" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define count    / display "n";
	define pct_row  / display "%" format=8.1;
run;

%m_std_close;
