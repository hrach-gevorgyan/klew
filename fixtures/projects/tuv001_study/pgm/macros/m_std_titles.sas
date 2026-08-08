/*****************************************************************************/
/* m_std_titles.sas - Shared ODS-open/title and ODS-close pair for the TFL  */
/* layer, so 27 tables, listings and figures agree on how a destination     */
/* opens and a title reads instead of each one repeating the same four      */
/* lines with its own small drift.                                         */
/*****************************************************************************/

%macro m_std_open(dest=, title1=, style=journal);
	/* dest arrives already quoted ("output/tables/t_x.rtf") - not re-quoted */
	/* here, so a caller passing a single quoted token is exactly what lets */
	/* Klew's own output-macro scan read the deliverable name off the call. */
	ods rtf file=&dest style=&style;
	title1 "&title1";
%mend m_std_open;

%macro m_std_close;
	title;
	ods rtf close;
%mend m_std_close;
