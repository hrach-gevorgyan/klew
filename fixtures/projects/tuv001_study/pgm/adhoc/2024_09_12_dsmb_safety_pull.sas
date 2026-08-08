/*****************************************************************************/
/* 2024_09_12_dsmb_safety_pull.sas - Ad hoc AE/SAE counts for the           */
/* scheduled DSMB safety review (DESIGN.md Section 1: periodic safety        */
/* review, one planned interim analysis).                                   */
/*                                                                          */
/* Built straight from SDTM, not ADAM.ADAE - the DSMB meeting date fell     */
/* between two production TFL cycles, and a periodic count did not         */
/* justify re-running the whole ADaM/TFL pipeline early for it. Printed to  */
/* the LISTING destination and pasted into the DSMB slide deck by hand;     */
/* nothing here is a study deliverable.                                    */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

proc sql;
	create table work.ae_dsmb as
	select a.usubjid, d.arm,
	       max(case when a.aeser = "Y" then 1 else 0 end) as anysae,
	       max(case when a.aetoxgr >= "3" then 1 else 0 end) as anygr3
	from sdtm.ae as a
	inner join sdtm.dm as d
	on a.usubjid = d.usubjid
	group by a.usubjid, d.arm;
quit;

proc freq data=work.ae_dsmb;
	tables arm * anysae * anygr3 / list;
run;
