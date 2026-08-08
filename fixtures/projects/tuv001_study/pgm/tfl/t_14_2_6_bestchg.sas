/*****************************************************************************/
/* t_14_2_6_bestchg.sas - Best Percent Change in Target Lesion Sum         */
/*                        of Diameters from Baseline (BICR)                */
/* SDTM.TR (BICR) + ADAM.ADSL -> t_14_2_6_bestchg.rtf                       */
/*                                                                          */
/* Sum of target lesion diameters per visit, best (most negative) percent  */
/* change from baseline across all post-baseline visits - this is a        */
/* RECIST-standard derivation with no ADaM-standard home of its own, so    */
/* it is computed here directly from TR rather than invented as an ADaM    */
/* variable nothing else uses.                                             */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sql;
	create table work.sumdiam as
	select usubjid, visitnum, sum(trstresn) as sumdiam
	from sdtm.tr
	where treval = "INDEPENDENT ASSESSOR" and tulinid in
	      (select tulinid from sdtm.tu where tucat = "TARGET")
	group by usubjid, visitnum;
quit;

proc sql;
	create table work.baseline as
	select usubjid, sumdiam as basesum
	from work.sumdiam
	where visitnum = -1;
quit;

data work.pchg;
	merge work.sumdiam (in=inpost where=(visitnum > 0))
	      work.baseline;
	by usubjid;
	if inpost and not missing(basesum) and basesum > 0;
	pchg = 100 * (sumdiam - basesum) / basesum;
run;

proc sql;
	create table work.best as
	select usubjid, min(pchg) as bestpchg
	from work.pchg
	group by usubjid;
quit;

data work.report;
	merge work.best (in=inb)
	      adam.adsl (in=insl keep=usubjid trt01p saffl);
	by usubjid;
	if inb and insl and saffl = "Y";
run;

%m_std_open(dest="output/tables/t_14_2_6_bestchg.rtf", title1=%str(Table 14.2.6  Best Percent Change in Target Lesion Sum of Diameters from Baseline (BICR)));

proc means data=work.report n mean std median min max maxdec=1;
	class trt01p;
	var bestpchg;
run;

%m_std_close;
