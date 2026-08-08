/*****************************************************************************/
/* qc_t_14_3_1_ae_overall.sas - Independent QC of Table 14.3.1             */
/* ADAM.ADAE + ADAM.ADSL -> a second "any TEAE" subject count, compared by  */
/* hand against t_14_3_1_ae_overall.rtf - the production table's numbers    */
/* live in an RTF file, not a dataset, the same limitation noted in         */
/* qc_t_14_2_1_pfs.sas.                                                    */
/*                                                                          */
/* Deliberately a DATA step, not the production table's PROC SQL - the     */
/* headline number (any TEAE, by treatment) reproduced a different way,    */
/* not the same query re-run.                                              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

proc sort data=adam.adae (keep=usubjid trtemfl) out=work.ae_sorted;
	by usubjid;
run;

data work.anytea;
	set work.ae_sorted;
	by usubjid;
	retain flag;
	if first.usubjid then flag = 0;
	if trtemfl = "Y" then flag = 1;
	if last.usubjid then output;
	keep usubjid flag;
run;

data work.qc_summary;
	merge adam.adsl (in=insl keep=usubjid trt01p saffl)
	      work.anytea;
	by usubjid;
	if insl and saffl = "Y";
	if flag = . then flag = 0;
run;

ods rtf file="output/tables/qc_t_14_3_1_ae_overall.rtf" style=journal;

title "QC Table 14.3.1  Any Treatment-Emergent AE - Independent Reproduction";

proc means data=work.qc_summary sum maxdec=0;
	class trt01p;
	var flag;
run;

ods rtf close;
title;
