/*****************************************************************************/
/* adex.sas - Exposure Analysis Dataset                                    */
/* SDTM.EX + ADAM.ADSL -> ADAM.ADEX                                        */
/* Relative dose intensity: cumulative dose actually taken over the        */
/* planned dose for the same duration on treatment, not over the whole     */
/* study - a subject who discontinues early is not penalized for the days  */
/* they were never supposed to be dosed.                                   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

/* Its own WORK name, not "work.exsum" - adsl.sas already uses that one for */
/* its own, unrelated EX summary, and both are %included in run_adam.sas's */
/* single session. Reusing the name would not error - the second write     */
/* just wins - but it is exactly the kind of accident a reordered %include */
/* turns into a silently wrong number, and there is no reason to court it  */
/* when the two summaries do not need to share anything. */
proc sql;
	create table work.exdosesum as
	select usubjid,
	       sum(exdose) as cumdosea,
	       count(distinct exstdtc) as ndays
	from sdtm.ex
	group by usubjid;
quit;

data adam.adex;
	merge work.exdosesum (in=inex)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl trtsdt trtedt);
	by usubjid;
	if inex and insl and saffl = "Y";

	trtdur = trtedt - trtsdt + 1;
	plandose = 200 * trtdur;
	cumdosep = plandose;

	if not missing(cumdosea) and not missing(cumdosep) and cumdosep > 0 then
		rdi = round(100 * cumdosea / cumdosep, 0.1);

	label usubjid  = "Unique Subject Identifier"
	      trt01p   = "Planned Treatment for Period 01"
	      trt01a   = "Actual Treatment for Period 01"
	      cumdosea = "Cumulative Dose, Actual"
	      cumdosep = "Cumulative Dose, Planned"
	      trtdur   = "Duration of Treatment (Days)"
	      rdi      = "Relative Dose Intensity (%)";
run;
