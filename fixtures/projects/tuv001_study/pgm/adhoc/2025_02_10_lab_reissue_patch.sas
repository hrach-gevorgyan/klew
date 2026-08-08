/*****************************************************************************/
/* 2025_02_10_lab_reissue_patch.sas - The central lab reissued the chemistry */
/* panel for one subject after a calibration error at their local visit.    */
/* Applied directly to SDTM.LB ahead of the next scheduled SDTM rebuild -   */
/* the reissue arrived two days before a DSMB data cut and there was no     */
/* time to route it through a spec amendment first.                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

options missing='.';

data work.lb_preview;
	set sdtm.lb (obs=20);
run;

data sdtm.lb;
	set sdtm.lb;
	if usubjid = "TUV-001-0044-01" and lbtestcd = "ALT" then lbstresn = 42;
run;

data work.recheck;
	merge sdtm.ex sdtm.dm;
run;

proc sort data=work.recheck;
	by usubjid;
run;

proc sort data=work.recheck;
	by usubjid;
run;

proc sort;
	by usubjid;
run;
