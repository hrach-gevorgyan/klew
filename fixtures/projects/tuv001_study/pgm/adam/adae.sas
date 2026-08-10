/*****************************************************************************/
/* adae.sas - Adverse Events Analysis Dataset                              */
/* SDTM.AE + ADAM.ADSL -> ADAM.ADAE                                        */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data adam.adae;
	merge sdtm.ae (in=inae)
	      adam.adsl (in=insl keep=usubjid trt01p trt01a saffl randdt);
	by usubjid;
	if inae and insl and saffl = "Y";

	length trtemfl $1;
	trtemfl = trtemfl;   /* carried through from SDTM.AE, not re-derived */

	astdt = input(aestdtc, is8601da.);
	if not missing(aeendtc) then aendt = input(aeendtc, is8601da.);

	aseq = aeseq;

	/* One row per AE also gets the toxicity grade as a numeric analysis    */
	/* variable, since AETOXGR on the SDTM side is character per CDISC CT.  */
	atoxgrn = input(aetoxgr, best8.);

	label usubjid = "Unique Subject Identifier"
	      trt01p  = "Planned Treatment for Period 01"
	      trt01a  = "Actual Treatment for Period 01"
	      trtemfl = "Treatment Emergent Flag"
	      astdt   = "Analysis Start Date"
	      aendt   = "Analysis End Date"
	      aseq    = "Analysis Sequence Number"
	      atoxgrn = "Analysis Toxicity Grade";
run;
