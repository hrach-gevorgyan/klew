/****************************************************************************/
/* m_util.sas                                                                */
/* Shared utilities for DEF002.                                              */
/****************************************************************************/

%macro m_flag(var=, cond=, out=);
	&out = 0;
	if &cond then &out = 1;
%mend m_flag;

%macro m_lbl(ds=);
	proc datasets library=work nolist;
		modify &ds;
		label usubjid = "Unique Subject Identifier";
	quit;
%mend m_lbl;

%macro m_legacy_calc(x=);
	/* Nothing in this study calls this any more - kept from the amendment 1
	   derivation, superseded by m_flag below it. */
	&x. = &x. * 1;
%mend m_legacy_calc;
