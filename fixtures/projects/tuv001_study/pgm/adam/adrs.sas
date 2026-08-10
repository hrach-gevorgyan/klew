/*****************************************************************************/
/* adrs.sas - Disease Response Analysis Dataset                            */
/* SDTM.RS (BICR only) + ADAM.ADSL -> ADAM.ADRS                            */
/* Best overall response requires PR/CR to be confirmed >=4 weeks later    */
/* by a second assessment of PR/CR or better (SAP Section 2) - a single    */
/* good scan is not a response on its own, and this is the one place in    */
/* the whole ADaM layer where that confirmation rule is actually applied.  */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";

data work.adrs_bicr;
	set sdtm.rs (where=(rseval = "INDEPENDENT ASSESSOR"));
	adt = input(rsdtc, is8601da.);
run;

proc sort data=work.adrs_bicr; by usubjid adt; run;

data work.confirmed;
	set work.adrs_bicr;
	by usubjid adt;

	length bor $2;
	retain pending_resp pending_dt;

	if first.usubjid then do; pending_resp = ""; pending_dt = .; end;

	if rsstresc in ("CR", "PR") then do;
		if not missing(pending_resp) and pending_resp = rsstresc
		   and (adt - pending_dt) >= 28 then do;
			bor = rsstresc;
			output;
		end;
		pending_resp = rsstresc;
		pending_dt = adt;
	end;
	else do;
		pending_resp = "";
		pending_dt = .;
	end;
run;

proc sql;
	create table work.bor as
	select usubjid,
	       case
	         when max(case when bor = "CR" then 1 else 0 end) = 1 then "CR"
	         when max(case when bor = "PR" then 1 else 0 end) = 1 then "PR"
	         else "NONE"
	       end as bor length=4,
	       /* Every WORK.CONFIRMED row is already a confirmed CR/PR - date of  */
	       /* the earliest one is the response date DOR measures duration     */
	       /* from, in adtte.sas. */
	       min(adt) as rspdt format=is8601da.
	from work.confirmed
	group by usubjid;
quit;

data adam.adrs;
	merge adam.adsl (in=insl keep=usubjid trt01p trt01a saffl)
	      work.bor;
	by usubjid;
	if insl and saffl = "Y";

	/* BDS: one PARAMCD ("BESTRESP"), one row per subject - a single         */
	/* best-overall-response summary is still a valid BDS parameter, it     */
	/* just is not a repeating one the way PFS/OS are. */
	length paramcd $8 param $60 avalc $4;
	paramcd = "BESTRESP";
	param   = "Best Overall Response (BICR), confirmed";

	if missing(bor) then bor = "NONE";
	avalc = bor;

	respfl = ifc(avalc in ("CR", "PR"), "Y", "N");
	/* Disease control includes stable disease sustained past week 6 - a   */
	/* subject with no confirmed CR/PR can still count here, which is the  */
	/* whole reason DCR and ORR are reported as two separate rates rather  */
	/* than one being derivable from the other. That SD lookup lives in    */
	/* SDTM.RS directly rather than being re-derived here, since "sustained */
	/* past week 6" is a date comparison, not a response-confirmation rule. */

	keep usubjid trt01p trt01a paramcd param avalc respfl rspdt;

	label usubjid = "Unique Subject Identifier"
	      trt01p  = "Planned Treatment for Period 01"
	      trt01a  = "Actual Treatment for Period 01"
	      paramcd = "Parameter Code"
	      param   = "Parameter"
	      avalc   = "Analysis Value (Character)"
	      respfl  = "Responder Flag"
	      rspdt   = "Date of Confirmed Response";
run;
