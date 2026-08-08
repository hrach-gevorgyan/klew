/*****************************************************************************/
/* dm.sas - Demographics                                                    */
/* RAW.DEMOG + RAW.RANDOM + RAW.DISPOSITION -> SDTM.DM                      */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.dm0;
	merge raw.demog (in=indm)
	      raw.random (in=inrand)
	      raw.disposition (in=indisp keep=subjid dsstdat dsdecod);
	by subjid;
	if indm and inrand;

	length usubjid $20 studyid $10 domain $2 arm actarm $20;
	studyid = "&studyid";
	domain  = "DM";
	usubjid = catx("-", studyid, subjid);

	age = intck("year", brthdat, randdat) -
	      (month(randdat) < month(brthdat) or
	       (month(randdat) = month(brthdat) and day(randdat) < day(brthdat)));
	ageu = "YEARS";

	arm    = trtarm;
	actarm = trtarm;

	rfstdtc = put(exstdat, is8601da.);
	rfxstdtc = rfstdtc;

	if indisp and dsdecod = "DEATH" then do;
		dthfl = "Y";
		dthdtc = put(dsstdat, is8601da.);
	end;
	else dthfl = "";

	rficdtc = put(icdat, is8601da.);
run;

data sdtm.dm;
	set work.dm0 (keep=studyid domain usubjid subjid rfstdtc rfxstdtc
	                    rficdtc dthdtc dthfl sex race ethnic country
	                    age ageu arm actarm brthdat);
	rename subjid = siteid;
run;
