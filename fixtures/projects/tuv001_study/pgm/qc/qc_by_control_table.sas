/*****************************************************************************/
/* qc_by_control_table.sas - Generic QC entry point, driven by a control     */
/* row rather than one program per domain. Which domain runs, and the       */
/* per-site breakdown within it, are both decided at run time from data -   */
/* the price of that flexibility is that neither can be read out of the     */
/* source, which is exactly what Klew's lineage picture is for stating      */
/* plainly rather than guessing at.                                        */
/*                                                                          */
/* See pgm/tfl/t_14_2_7_sens.sas for the study's other run-time-generated   */
/* case (a missing %include, not a dynamic name) - a different failure      */
/* mode, kept in its own program rather than folded in here.               */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

libname qc "data/qc";

data work.control;
	length srcds $16 outds $16;
	input srcds $ outds $;
	datalines;
sdtm.ae qc.aechk
;
run;

data _null_;
	set work.control (obs=1);
	call symputx("srcds", srcds);
	call symputx("outds", outds);
run;

data &outds;
	set &srcds;
run;

proc sort data=sdtm.dm out=work.dm_by_site; by siteid; run;

data _null_;
	set work.dm_by_site;
	by siteid;
	if first.siteid then
		call execute('proc freq data=sdtm.dm; where siteid="' || siteid || '"; tables sex; run;');
run;
