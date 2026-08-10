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

	length usubjid $20 studyid $10 domain $2 arm actarm $20 armcd actarmcd $8;
	studyid = "&studyid";
	domain  = "DM";
	usubjid = catx("-", studyid, subjid);

	age = intck("year", brthdat, randdat) -
	      (month(randdat) < month(brthdat) or
	       (month(randdat) = month(brthdat) and day(randdat) < day(brthdat)));
	ageu = "YEARS";

	arm    = trtarm;
	actarm = trtarm;
	/* TA's two coded arms are "TUV"/"PLACEBO" (see ta.sas); trtarm's free    */
	/* text always starts with one or the other, so a prefix match is enough */
	/* to give DM the coded value TA and downstream ADaM programs both need. */
	armcd    = ifc(trtarm =: "TUV", "TUV", "PLACEBO");
	actarmcd = armcd;

	rfstdtc = put(exstdat, is8601da.);
	rfxstdtc = rfstdtc;

	/* Reference End Date: date last known to be on study. For a subject who */
	/* has discontinued, that is the disposition date; DM does not otherwise */
	/* have a later date available to it and leaves RFENDTC missing for a    */
	/* subject still on study, rather than guessing one. */
	if indisp then rfendtc = put(dsstdat, is8601da.);

	if indisp and dsdecod = "DEATH" then do;
		dthfl = "Y";
		dthdtc = put(dsstdat, is8601da.);
	end;
	else dthfl = "";

	rficdtc = put(icdat, is8601da.);
run;

data sdtm.dm;
	/* SITEID comes from RAW.DEMOG as collected - it is not derived from      */
	/* SUBJID, and SUBJID stays SUBJID. BRTHDAT is dropped here (kept only    */
	/* long enough to derive AGE, above): SDTM reduces date of birth to       */
	/* AGE/AGEU by design, and this dataset is copied verbatim into the       */
	/* submitted dm.xpt - a real date of birth has no business riding along. */
	set work.dm0 (keep=studyid domain usubjid subjid siteid rfstdtc rfxstdtc
	                    rfendtc rficdtc dthdtc dthfl sex race ethnic country
	                    age ageu arm actarm armcd actarmcd);

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      subjid   = "Subject Identifier for the Study"
	      siteid   = "Study Site Identifier"
	      rfstdtc  = "Subject Reference Start Date/Time"
	      rfxstdtc = "Date/Time of First Study Treatment"
	      rfendtc  = "Subject Reference End Date/Time"
	      rficdtc  = "Date/Time of Informed Consent"
	      dthdtc   = "Date/Time of Death"
	      dthfl    = "Subject Death Flag"
	      sex      = "Sex"
	      race     = "Race"
	      ethnic   = "Ethnicity"
	      country  = "Country"
	      age      = "Age"
	      ageu     = "Age Units"
	      arm      = "Description of Planned Arm"
	      actarm   = "Description of Actual Arm"
	      armcd    = "Planned Arm Code"
	      actarmcd = "Actual Arm Code";
run;
