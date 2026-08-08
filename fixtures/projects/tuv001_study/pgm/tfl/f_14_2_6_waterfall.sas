/*****************************************************************************/
/* f_14_2_6_waterfall.sas - Waterfall Plot, Best Percent Change in Target  */
/*                          Lesion Sum of Diameters from Baseline (BICR)   */
/* WORK.REPORT (built by t_14_2_6_bestchg.sas) -> f_14_2_6_waterfall.rtf   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

%include "pgm/tfl/t_14_2_6_bestchg.sas";

proc sort data=work.report; by descending bestpchg; run;

data work.waterfall;
	set work.report;
	subj_order = _n_;
run;

ods graphics on / reset width=8in height=4.5in imagefmt=png;
%m_std_open(dest="output/figures/f_14_2_6_waterfall.rtf", title1=%str(Figure 14.2.6  Waterfall Plot of Best Percent Change in Target Lesion Sum of Diameters (BICR)));

proc sgplot data=work.waterfall;
	vbar subj_order / response=bestpchg group=trt01p groupdisplay=cluster;
	refline 20 -30 / axis=y lineattrs=(pattern=dash color=gray);
	xaxis display=(noticks novalues) label="Subject (sorted by best response)";
	yaxis label="Best % Change from Baseline";
	keylegend / title="Treatment";
run;

ods graphics off;
%m_std_close;
