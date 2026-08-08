/****************************************************************************/
/* 20_tlf_demog.sas                                                          */
/* Demographics summary table. ADAM.ADSL -> t_demog.rtf.                     */
/****************************************************************************/

proc freq data=adam.adsl noprint;
	where saffl = "Y";
	tables arm / out=work.arm_n;
run;

ods rtf file="output/t_demog.rtf" style=journal;

proc report data=work.arm_n nowd;
	column arm count;
	define arm / display;
	define count / display;
run;

ods rtf close;
