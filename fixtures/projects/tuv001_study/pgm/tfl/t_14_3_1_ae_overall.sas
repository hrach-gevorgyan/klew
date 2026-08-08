/*****************************************************************************/
/* t_14_3_1_ae_overall.sas - Overall Summary of Adverse Events             */
/* ADAM.ADAE + ADAM.ADSL -> t_14_3_1_ae_overall.rtf                        */
/* One row per subject per category (any TEAE, any related, any serious,   */
/* any grade >=3, any leading to discontinuation, any fatal) - a subject   */
/* with five TEAEs counts once per category, never five times.             */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.flags as
	select usubjid, trt01p,
	       max(case when trtemfl = "Y" then 1 else 0 end) as anytea,
	       max(case when trtemfl = "Y" and aerel = "RELATED" then 1 else 0 end) as anyrelae,
	       max(case when trtemfl = "Y" and aeser = "Y" then 1 else 0 end) as anysae,
	       max(case when trtemfl = "Y" and atoxgrn >= 3 then 1 else 0 end) as anygr3,
	       max(case when trtemfl = "Y" and aeacn = "DRUG WITHDRAWN" then 1 else 0 end) as anydisc,
	       max(case when aeout = "FATAL" then 1 else 0 end) as anyfatal
	from adam.adae
	group by usubjid, trt01p;
quit;

data work.summary;
	merge adam.adsl (in=insl keep=usubjid trt01p saffl)
	      work.flags;
	by usubjid;
	if insl and saffl = "Y";
	array f{6} anytea anyrelae anysae anygr3 anydisc anyfatal;
	do i = 1 to 6;
		if f{i} = . then f{i} = 0;
	end;
	drop i;
run;

%m_std_open(dest="output/tables/t_14_3_1_ae_overall.rtf", title1=%str(Table 14.3.1  Overall Summary of Adverse Events (Safety Population)));

proc means data=work.summary sum maxdec=0;
	class trt01p;
	var anytea anyrelae anysae anygr3 anydisc anyfatal;
run;

%m_std_close;
