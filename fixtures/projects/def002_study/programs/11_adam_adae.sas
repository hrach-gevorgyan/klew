/****************************************************************************/
/* 11_adam_adae.sas                                                          */
/* Adverse events analysis dataset. SDTM.AE + ADAM.ADSL -> ADAM.ADAE.        */
/****************************************************************************/

data adam.adae;
	merge
		sdtm.ae (in=inae)
		adam.adsl (in=insl keep=usubjid trt01pn saffl);
	by usubjid;
	if inae and insl;

	aeseq = _n_;
run;

/* Copied from a proc that genuinely needs QUIT (PROC SQL) and never trimmed -
   real code does this constantly. The trailing QUIT has no open step by the
   time it runs and must be reported as exactly that, not mistaken for a
   parse failure that loses the rest of the file. */
proc sort data=adam.adae;
	by usubjid aeseq;
run;
quit;

data adam.adae;
	set adam.adae;
	aedecod = strip(aedecod);
run;
