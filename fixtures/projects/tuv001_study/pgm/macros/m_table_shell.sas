/*****************************************************************************/
/* m_table_shell.sas - Generic table shell, grown one parameter at a time    */
/* as each new table asked for something the last one didn't need. Nothing  */
/* in this study calls it yet - kept as a starting point for a table whose   */
/* shell would otherwise be written from scratch.                          */
/*****************************************************************************/

%macro m_table_shell(
	data=,
	class=,
	var=,
	stat=,
	title1=,
	title2=,
	footnote=,
	dest=,
	style=journal,
	decimals=1,
	orient=landscape
);
	ods rtf file="&dest" style=&style;
	options orientation=&orient;
	title1 "&title1";
	title2 "&title2";
	proc means data=&data &stat maxdec=&decimals;
		class &class;
		var &var;
	run;
	footnote1 "&footnote";
	ods rtf close;
%mend m_table_shell;
