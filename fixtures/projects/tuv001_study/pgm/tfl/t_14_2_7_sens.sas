/*****************************************************************************/
/* t_14_2_7_sens.sas - Tipping-point sensitivity analysis, PFS. Started      */
/* after the FDA information request, to replace the hand-built             */
/* output/tables/t_14_2_7_sens_manual.rtf that met the IR deadline while    */
/* this was still being written. Not wired into run_tfl.sas yet - it        */
/* cannot run until m_tipping_point.sas is actually committed.              */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";
%include "pgm/macros/m_tipping_point.sas";

data work.pfs;
	merge adam.adtte (where=(paramcd = "PFS"))
	      adam.adsl (keep=usubjid saffl);
	by usubjid;
	if saffl = "Y";
run;

%m_std_open(dest="output/tables/t_14_2_7_sens.rtf", title1=%str(Table 14.2.7  Tipping-Point Sensitivity Analysis, PFS (ITT Population)));

%m_tipping_point(data=work.pfs, time=aval, censor=cnsr, trt=trt01p);

%m_std_close;
