/*****************************************************************************/
/* lb.sas - Laboratory                                                      */
/* RAW.LABS -> SDTM.LB                                                      */
/*                                                                          */
/* Central lab results are already SI; local lab results (used only when   */
/* a site has no central lab access, e.g. urgent unscheduled draws) are    */
/* converted using the central lab's own conversion factors, per DMP       */
/* Section 3, not re-derived here - RAW.LABS already carries both the      */
/* original and converted result so this program never invents a factor.  */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

data sdtm.lb;
	set raw.labs;
	by subjid visitnum lbtestcd;

	length studyid $10 domain $2 usubjid $20 lbtest $100 lbcat $40;
	studyid = "&studyid";
	domain  = "LB";
	usubjid = catx("-", studyid, subjid);

	lbcat = category;
	lbtest = testname;

	lborres  = origres;
	lborresu = origunit;
	lbstresc = strip(put(siresult, best12.));
	lbstresn = siresult;
	lbstresu = siunit;

	lbornrlo = nrlo;
	lbornrhi = nrhi;

	if not missing(lbstresn) and not missing(lbornrlo) and not missing(lbornrhi) then do;
		if lbstresn < lbornrlo then lbnrind = "LOW";
		else if lbstresn > lbornrhi then lbnrind = "HIGH";
		else lbnrind = "NORMAL";
	end;

	lbdtc = put(labdat, is8601da.);

	lbseq + 1;
	if first.subjid then lbseq = 1;

	label studyid  = "Study Identifier"
	      domain   = "Domain Abbreviation"
	      usubjid  = "Unique Subject Identifier"
	      lbtest   = "Lab Test or Examination Name"
	      lbcat    = "Category for Lab Test"
	      lborres  = "Result or Finding in Original Units"
	      lborresu = "Original Units"
	      lbstresc = "Character Result/Finding in Standard Format"
	      lbstresn = "Numeric Result/Finding in Standard Units"
	      lbstresu = "Standard Units"
	      lbornrlo = "Reference Range Lower Limit-Std Units"
	      lbornrhi = "Reference Range Upper Limit-Std Units"
	      lbnrind  = "Reference Range Indicator"
	      lbdtc    = "Date/Time of Specimen Collection"
	      lbseq    = "Sequence Number";
run;
