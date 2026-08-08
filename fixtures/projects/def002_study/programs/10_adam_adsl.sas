/****************************************************************************/
/* 10_adam_adsl.sas                                                          */
/* Subject-level analysis dataset. SDTM.DM -> ADAM.ADSL.                     */
/****************************************************************************/

%include "macros/m_util.sas";

/* An ordinary top-level macro definition, not nested inside anything - the
   near-miss that proves the mid-statement handling in 03_sdtm_lb.sas has
   not changed how the common case works. */
%macro derive_trt(dsin=, dsout=);
	data &dsout;
		set &dsin;
		trt01pn = 1;
		if arm = "PLACEBO" then trt01pn = 0;
		else if arm = "DEF 20 MG" then trt01pn = 2;
	run;
%mend derive_trt;

%derive_trt(dsin=sdtm.dm, dsout=work.dm_trt);

data adam.adsl;
	set work.dm_trt;

	%m_flag(var=age, cond=age >= 65, out=agegr1fl);

	saffl = "Y";
	ittfl = "Y";
run;

proc sort data=adam.adsl;
	by usubjid;
run;
