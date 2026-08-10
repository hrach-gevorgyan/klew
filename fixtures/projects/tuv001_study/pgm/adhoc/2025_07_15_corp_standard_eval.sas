/*****************************************************************************/
/* 2025_07_15_corp_standard_eval.sas - Trial run of the corporate standard   */
/* startup header and region-code catalog, ahead of a decision on whether    */
/* to adopt them for TUV-001's next protocol amendment. A one-off           */
/* evaluation, not part of the study's own production code, which is why    */
/* the notes it produces were quieted rather than left in the log for       */
/* something nobody was going to review anyway.                            */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

options nonotes;
options missing="NA";

%include "\\corpshare\biostat\macros\std_header.sas";
%corp_audit_trail;

proc print data=sdtm.dm (obs=10);
	format siteid $sitegrpf.;
	var usubjid siteid country;
run;
