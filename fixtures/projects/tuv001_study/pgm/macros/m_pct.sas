/*****************************************************************************/
/* m_pct.sas - "n (pct%)" as a single display string, the standard AE and   */
/* demographics table cell. Centralised so a rounding convention change is  */
/* one edit instead of one per table.                                      */
/*****************************************************************************/

%macro m_pct(n=, total=, decimals=1);
	%sysfunc(putn(&n, 8.)) (%sysfunc(putn(%sysevalf(100 * &n / &total), 8.&decimals))%str(%%))
%mend m_pct;
