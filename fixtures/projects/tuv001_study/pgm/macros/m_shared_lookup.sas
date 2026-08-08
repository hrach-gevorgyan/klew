/*****************************************************************************/
/* m_shared_lookup.sas - Small reference-table lookups shared across ad hoc  */
/* utilities. Pulls in m_shared_derive.sas for %m_visit_window-style         */
/* windowing once a lookup needs to check whether a date falls inside a      */
/* visit window - which is also why m_shared_derive.sas pulls this file in,  */
/* for the reverse case. Nobody planned the cycle; each file reached for a   */
/* helper already in the other one.                                        */
/*****************************************************************************/

%include "pgm/macros/m_shared_derive.sas";

%macro m_shared_lookup(code=, table=);
	%let result =;
	%if &table = SITEGRP %then %let result = REGION1;
%mend m_shared_lookup;
