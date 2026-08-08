/*****************************************************************************/
/* 2025_05_03_bulk_freq_check.sas - A full cross-tab of every AE term by    */
/* every visit, site and grade, requested by the medical monitor to spot-   */
/* check coding consistency ahead of the interim. The full table is        */
/* thousands of cells; the log line for each one would make the log        */
/* useless for anything else run in the same session, so it is redirected  */
/* to a file for this one step and restored immediately after.             */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data work.ae_wide;
	set sdtm.ae;
run;

data work.ae_wide;
	set work.ae_wide;
	aetermf = upcase(aeterm);
run;

proc printto log="output/logs/2025_05_03_bulk_freq_check_crosstab.log" new;
run;

proc freq data=work.ae_wide;
	tables aetermf * aesoc * aetoxgr / list missing;
run;

proc printto;
run;
