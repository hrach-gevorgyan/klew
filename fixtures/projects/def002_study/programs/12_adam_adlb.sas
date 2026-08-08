/****************************************************************************/
/* 12_adam_adlb.sas                                                          */
/* Lab analysis dataset. SDTM.LB + ADAM.ADSL -> ADAM.ADLB.                   */
/****************************************************************************/

/* The unit-conversion step is noisy - every out-of-range flag writes a NOTE -
   so the log is redirected around it and restored after. Real code does
   this, and the restore is what makes it safe; a program that redirects
   PRINTTO and never restores it is a different, worse finding. */
proc printto log="&outpath./logs/12_adam_adlb_convert.log" new;
run;

data work.lb_conv;
	set sdtm.lb;
	if lbtestcd = "ALT" and lbstresn > 1000 then put "NOTE: out-of-range ALT " usubjid=;
	lbstresn_si = lbstresn * 0.0166;
run;

proc printto;
run;

data adam.adlb;
	merge
		work.lb_conv (in=inlb)
		adam.adsl (in=insl keep=usubjid trt01pn saffl);
	by usubjid;
	if inlb and insl;
run;
