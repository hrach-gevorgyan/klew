/*****************************************************************************/
/* build_xpt_sdtm.sas - Converts every permanent SDTM dataset to SAS         */
/* Transport (XPORT v5) format, one member per file, per the submission     */
/* convention - not one file holding all 23 domains.                       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

%macro make_sdtm_xpt(domain=);
	libname xpt xport "submission/m5/datasets/tuv001/tabulations/sdtm/&domain..xpt";
	proc copy in=sdtm out=xpt;
		select &domain;
	run;
	libname xpt clear;
%mend make_sdtm_xpt;

%make_sdtm_xpt(domain=dm);
%make_sdtm_xpt(domain=suppdm);
%make_sdtm_xpt(domain=se);
%make_sdtm_xpt(domain=sv);
%make_sdtm_xpt(domain=ex);
%make_sdtm_xpt(domain=cm);
%make_sdtm_xpt(domain=ae);
%make_sdtm_xpt(domain=ds);
%make_sdtm_xpt(domain=mh);
%make_sdtm_xpt(domain=lb);
%make_sdtm_xpt(domain=vs);
%make_sdtm_xpt(domain=eg);
%make_sdtm_xpt(domain=sc);
%make_sdtm_xpt(domain=tu);
%make_sdtm_xpt(domain=tr);
%make_sdtm_xpt(domain=rs);
%make_sdtm_xpt(domain=ta);
%make_sdtm_xpt(domain=te);
%make_sdtm_xpt(domain=ti);
%make_sdtm_xpt(domain=tv);
%make_sdtm_xpt(domain=ts);
%make_sdtm_xpt(domain=suppae);
%make_sdtm_xpt(domain=relrec);
