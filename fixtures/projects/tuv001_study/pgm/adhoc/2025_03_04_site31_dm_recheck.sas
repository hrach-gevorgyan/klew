/*****************************************************************************/
/* 2025_03_04_site31_dm_recheck.sas - One-off recheck of SITE31's           */
/* demographics after a monitoring visit flagged two subjects with          */
/* inconsistent screening ages between the EDC and the site's paper source. */
/*                                                                          */
/* Confirms the discrepancy is in the raw extract, not in SDTM.DM's own     */
/* derivation - dm.sas is not touched by this, it is a read-only check      */
/* run once and reported back to the site, not a fix.                      */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

proc print data=sdtm.dm (where=(siteid = "SITE31"));
	var usubjid siteid age sex;
run;

proc print data=raw.demog (where=(siteid = "SITE31"));
run;
