/*****************************************************************************/
/* build_xpt_adam.sas - Converts every permanent ADaM dataset to SAS        */
/* Transport (XPORT v5) format, one member per file.                       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

%macro make_adam_xpt(ds=);
	libname xpt xport "submission/m5/datasets/tuv001/analysis/adam/datasets/&ds..xpt";
	proc copy in=adam out=xpt;
		select &ds;
	run;
	libname xpt clear;
%mend make_adam_xpt;

%make_adam_xpt(ds=adsl);
%make_adam_xpt(ds=adae);
%make_adam_xpt(ds=advs);
%make_adam_xpt(ds=adlb);
%make_adam_xpt(ds=adeg);
%make_adam_xpt(ds=adcm);
%make_adam_xpt(ds=adex);
%make_adam_xpt(ds=adtte);
%make_adam_xpt(ds=adrs);
