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

proc sql;
	create table work.exsum as
	select usubjid,
	       sum(exdose) as cumdosea,
	       count(distinct exstdtc) as ndays
	from sdtm.ex
	group by usubjid;
quit;

data adam.adex;
	merge work.exsum (in=inex)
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
