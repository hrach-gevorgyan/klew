/*****************************************************************************/
/* l_16_2_9_narrative_data.sas - Structured data pull for safety            */
/* narratives (SAEs and deaths). Not narrative text - a listing of every    */
/* fact a medical writer needs to write one: AE dates and outcome, dose     */
/* changes, tumor assessments, disposition. Real narrative prose is         */
/* written by a person from this listing, not generated from it - which     */
/* is why submission/.../narratives.txt is a hand-written worked example    */
/* rather than this program's own output.                                  */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

data work.narr_subjects;
	set adam.adae (where=(aeser = "Y") keep=usubjid aeser)
	    adam.adsl (where=(dthfl = "Y") keep=usubjid dthfl);
	by usubjid;
	keep usubjid;
run;

proc sort data=work.narr_subjects nodupkey;
	by usubjid;
run;

data work.narr_ae;
	merge work.narr_subjects (in=insub)
	      adam.adae (keep=usubjid aedecod aeser atoxgrn astdt aendt aeacn aeout);
	by usubjid;
	if insub;
run;

data work.narr_ex;
	merge work.narr_subjects (in=insub)
	      adam.adsl (keep=usubjid trt01a trtsdt trtedt cumdose eosstt dcsreas eosdt dthfl dthdt);
	by usubjid;
	if insub;
run;

%m_std_open(dest="output/listings/l_16_2_9_narrative_data.rtf", title1=%str(Listing 16.2.9  Narrative Supporting Data (SAEs and Deaths)));

proc report data=work.narr_ex nowd;
	column usubjid trt01a trtsdt trtedt eosstt dcsreas eosdt dthfl dthdt;
run;

proc report data=work.narr_ae nowd;
	column usubjid aedecod astdt aendt atoxgrn aeacn aeout;
run;

%m_std_close;
