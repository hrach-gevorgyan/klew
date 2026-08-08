/*****************************************************************************/
/* m_shared_derive.sas - Small shared derivations for ad hoc utilities.     */
/* Pulls in m_shared_lookup.sas for the reference-table check a derivation   */
/* sometimes needs - see that file's own header for the other half of why    */
/* these two include each other.                                           */
/*****************************************************************************/

%include "pgm/macros/m_shared_lookup.sas";

%macro m_shared_derive(value=, unit=);
	%if &unit = MG %then &value;
	%else %sysevalf(&value * 1000);
%mend m_shared_derive;
