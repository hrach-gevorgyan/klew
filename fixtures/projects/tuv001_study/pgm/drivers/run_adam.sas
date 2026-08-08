/*****************************************************************************/
/* run_adam.sas - Batch driver for the ADaM layer.                         */
/* ADAM.ADSL first - every other dataset here merges it in for population   */
/* flags and treatment group. ADTTE moved up ahead of the other secondary   */
/* datasets for the interim analysis timeline, since PFS is the one number  */
/* the DSMB packet needs before anything else here.                        */
/*****************************************************************************/

%include "pgm/macros/m_assert_exists.sas";

%include "pgm/adam/adsl.sas";
%m_assert_exists(data=adam.adsl, minobs=1);

%include "pgm/adam/adtte.sas";

%include "pgm/adam/adae.sas";
%include "pgm/adam/adcm.sas";
%include "pgm/adam/adeg.sas";
%include "pgm/adam/adex.sas";
%include "pgm/adam/adlb.sas";
%include "pgm/adam/advs.sas";
%include "pgm/adam/adrs.sas";
