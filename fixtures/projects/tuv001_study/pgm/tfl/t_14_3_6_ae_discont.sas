/*****************************************************************************/
/* t_14_3_6_ae_discont.sas - Adverse Events Leading to Discontinuation     */
/* ADAM.ADAE -> t_14_3_6_ae_discont.rtf                                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.subj_pt_dc as
	select distinct usubjid, trt01p, aesoc, aedecod
	from adam.adae
	where trtemfl = "Y" and aeacn = "DRUG WITHDRAWN";
quit;

proc freq data=work.subj_pt_dc noprint;
	tables trt01p * aesoc * aedecod / out=work.pt_n_dc outpct;
run;

%m_std_open(dest="output/tables/t_14_3_6_ae_discont.rtf", title1=%str(Table 14.3.6  Adverse Events Leading to Study Drug Discontinuation (Safety Population)));

proc report data=work.pt_n_dc nowd;
	column aesoc aedecod trt01p count pct_row;
	define aesoc   / group "System Organ Class" order=data;
	define aedecod / group "Preferred Term" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define count    / display "n";
	define pct_row  / display "%" format=8.1;
run;

%m_std_close;
