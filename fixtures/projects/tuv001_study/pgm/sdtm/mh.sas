/*****************************************************************************/
/* mh.sas - Medical History                                                 */
/* RAW.MEDHIST -> SDTM.MH                                                   */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.mh;
	set raw.medhist;
	by subjid;

	length studyid $10 domain $2 usubjid $20 mhterm $200 mhdecod $100;
	studyid = "&studyid";
	domain  = "MH";
	usubjid = catx("-", studyid, subjid);

	mhterm  = verbatim;
	mhdecod = meddra_pt;

	if not missing(mhstdat) then mhstdtc = put(mhstdat, is8601da.);
	mhongo = ifc(ongoingfl = "Y", "Y", "N");

	mhseq + 1;
	if first.subjid then mhseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      mhterm   = "Reported Term for the Medical History Event"
	      mhdecod  = "Dictionary-Derived Term"
	      mhstdtc  = "Start Date/Time of Medical History Event"
	      mhongo   = "Ongoing Flag"
	      mhseq    = "Sequence Number";
run;
