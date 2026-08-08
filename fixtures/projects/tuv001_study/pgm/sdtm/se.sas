/*****************************************************************************/
/* se.sas - Subject Elements                                                */
/* SDTM.DM + RAW.DISPOSITION -> SDTM.SE                                     */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.se;
	set sdtm.dm (keep=studyid usubjid rfstdtc dthdtc);

	length domain $2 etcd element $20;
	domain = "SE";

	/* Every subject has a Screening element, then Treatment, then          */
	/* Follow-Up - the same three-element model for every arm since         */
	/* blinding means the element sequence cannot depend on ARM.            */
	etcd = "SCRN"; element = "Screening"; seq = 1;
	output;

	etcd = "TRT"; element = "Treatment"; sestdtc = rfstdtc; seq = 2;
	output;

	etcd = "FU"; element = "Follow-Up"; seq = 3;
	if not missing(dthdtc) then seendtc = dthdtc;
	output;
run;
