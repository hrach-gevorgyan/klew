/*****************************************************************************/
/* f_14_2_5_forest_pfs.sas - Forest Plot, PFS by Subgroup (BICR)           */
/* WORK.ALL_SUBGROUPS (built by t_14_2_5_subgroup_pfs.sas) ->               */
/* f_14_2_5_forest_pfs.rtf                                                  */
/*                                                                          */
/* Reads the subgroup hazard ratios back out of the table program's own    */
/* WORK output rather than recomputing them - one set of Cox models, one   */
/* place that can disagree with itself. Real driver scripts run the table  */
/* program immediately before this one for exactly that reason.            */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

%include "pgm/tfl/t_14_2_5_subgroup_pfs.sas";

data work.forest;
	set work.all_subgroups;
	label = catx(": ", subgroup, level);
run;

proc sort data=work.forest; by hazardratio; run;

ods graphics on / reset width=6.5in height=5in imagefmt=png;
%m_std_open(dest="output/figures/f_14_2_5_forest_pfs.rtf", title1=%str(Figure 14.2.5  Forest Plot of Progression-Free Survival by Subgroup (BICR)));

proc sgplot data=work.forest;
	scatter x=hazardratio y=label / xerrorlower=hrlowercl xerrorupper=hruppercl
	        markerattrs=(symbol=diamondfilled size=10px);
	refline 1 / axis=x lineattrs=(pattern=dash color=gray);
	xaxis label="Hazard Ratio (95% CI)" type=log;
	yaxis label="Subgroup" reverse;
run;

ods graphics off;
%m_std_close;
