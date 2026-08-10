/*****************************************************************************/
/* t_14_3_5_ae_serious.sas - Serious Adverse Events                        */
/* ADAM.ADAE -> t_14_3_5_ae_serious.rtf                                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.subj_pt_ser as
	select distinct usubjid, trt01p, aesoc, aedecod
	from adam.adae
	where trtemfl = "Y" and aeser = "Y";
quit;

proc freq data=work.subj_pt_ser noprint;
	tables trt01p * aesoc * aedecod / out=work.pt_n_ser outpct;
run;

%m_std_open(dest="output/tables/t_14_3_5_ae_serious.rtf", title1=%str(Table 14.3.5  Serious Adverse Events by SOC and Preferred Term (Safety Population)));

proc report data=work.pt_n_ser nowd;
	column aesoc aedecod trt01p count pct_row;
	define aesoc   / group "System Organ Class" order=data;
	define aedecod / group "Preferred Term" order=data;
	define trt01p  / group "Treatment" format=$trtf.;
	define count    / display "n";
	define pct_row  / display "%" format=8.1;
run;

%m_std_close;
