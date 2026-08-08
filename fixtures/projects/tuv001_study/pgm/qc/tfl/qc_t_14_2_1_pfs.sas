/*****************************************************************************/
/* qc_t_14_2_1_pfs.sas - Independent QC of Table 14.2.1 (PFS)              */
/* QC.ADTTE_PFS (from qc_adtte.sas) -> a second, independent hazard ratio  */
/* and log-rank p-value, compared by hand against t_14_2_1_pfs.rtf's       */
/* numbers rather than by PROC COMPARE - the production table's numbers    */
/* live in an RTF file, not a dataset, so there is nothing to programmatically*/
/* diff them against; a QC reviewer reads both and confirms agreement.      */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

data work.qc_pfs;
	merge qc.adtte_pfs (in=inq)
	      adam.adsl (keep=usubjid trt01p);
	by usubjid;
	if inq;
run;

ods rtf file="output/tables/qc_t_14_2_1_pfs.rtf" style=journal;

title "QC Table 14.2.1  Progression-Free Survival - Independent Reproduction";

proc lifetest data=work.qc_pfs notable;
	time aval * cnsr(1);
	strata trt01p;
run;

proc phreg data=work.qc_pfs;
	model aval * cnsr(1) = trt01p;
	hazardratio trt01p;
run;

ods rtf close;
title;
