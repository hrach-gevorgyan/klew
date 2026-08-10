/*****************************************************************************/
/* adcm.sas - Concomitant Medications Analysis Dataset                     */
/* SDTM.CM + ADAM.ADSL -> ADAM.ADCM                                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data adam.adcm;
	merge sdtm.cm (in=incm)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl trtsdt trtedt);
	by usubjid;
	if incm and insl and saffl = "Y";

	astdt = input(cmstdtc, is8601da.);
	if not missing(cmendtc) then aendt = input(cmendtc, is8601da.);

	/* Concomitant, not prior: started on or after treatment start. Prior   */
	/* medications (start before TRTSDT) are excluded from this analysis    */
	/* dataset by design - the SAP's concomitant medication listing         */
	/* (16.2.4.1) is about what was taken during the study, not before it.  */
	if astdt >= trtsdt then onthfl = "Y";
	else onthfl = "N";

	label usubjid = "Unique Subject Identifier"
	      trt01p  = "Planned Treatment for Period 01"
	      trt01a  = "Actual Treatment for Period 01"
	      astdt   = "Analysis Start Date"
	      aendt   = "Analysis End Date"
	      onthfl  = "On Treatment Record Flag";
run;
