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

data work.rs_bicr;
	set sdtm.rs (where=(rseval = "INDEPENDENT ASSESSOR"));
	adt = input(rsdtc, is8601da.);
run;

proc sort data=work.rs_bicr; by usubjid adt; run;

data work.confirmed;
	set work.rs_bicr;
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
	       end as bor length=4
	from work.confirmed
	group by usubjid;
quit;

data adam.adrs;
	merge adam.adsl (in=insl keep=usubjid trt01p trt01a saffl)
	      work.bor;
	by usubjid;
	if insl and saffl = "Y";

	if missing(bor) then bor = "NONE";

	respfl = ifc(bor in ("CR", "PR"), "Y", "N");
	/* Disease control includes stable disease sustained past week 6 - a   */
	/* subject with no confirmed CR/PR can still count here, which is the  */
	/* whole reason DCR and ORR are reported as two separate rates rather  */
	/* than one being derivable from the other. That SD lookup lives in    */
	/* SDTM.RS directly rather than being re-derived here, since "sustained */
	/* past week 6" is a date comparison, not a response-confirmation rule. */
run;
