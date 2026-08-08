/*****************************************************************************/
/* run_adam.sas - Batch driver for the ADaM layer.                         */
/* ADAM.ADSL first - every other dataset here merges it in for population   */
/* flags and treatment group. ADTTE is last because it is the one dataset   */
/* that reads a second ADaM dataset (ADRS) rather than only SDTM/ADSL.     */
/*****************************************************************************/

%include "pgm/macros/m_assert_exists.sas";

%include "pgm/adam/adsl.sas";
%m_assert_exists(data=adam.adsl, minobs=1);

%include "pgm/adam/adae.sas";
%include "pgm/adam/adcm.sas";
%include "pgm/adam/adeg.sas";
%include "pgm/adam/adex.sas";
%include "pgm/adam/adlb.sas";
%include "pgm/adam/advs.sas";
%include "pgm/adam/adrs.sas";

%include "pgm/adam/adtte.sas";
