/****************************************************************************/
/* 02_sdtm_ae.sas                                                            */
/* Adverse events. RAW.AELOG -> SDTM.AE.                                     */
/****************************************************************************/

%include "macros/m_util.sas";

data sdtm.ae;
	set raw.aelog;

	usubjid = catx("-", "DEF-002", strip(subjid));
	aeterm = strip(term);
	aedecod = strip(pt_term);

	%m_flag(var=aesev, cond="&aesev." = "SEVERE", out=aesevfl);
run;

proc sort data=sdtm.ae;
	by usubjid aestdtc;
run;

/* Tidy the labels on the way out - a real housekeeping step, and PROC
   DATASETS MODIFY/labelling is not one of the constructs Klew models: it
   should be reported as an unknown construct, not silently dropped. */
%m_lbl(ds=sdtm.ae);
