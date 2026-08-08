/*****************************************************************************/
/* run_all.sas - The whole study, in dependency order: SDTM before ADaM     */
/* before TFL. QC is deliberately not called from here - it runs from its   */
/* own schedule, independently of production, which is the point of it.    */
/*****************************************************************************/

%include "pgm/drivers/run_sdtm.sas";
%include "pgm/drivers/run_adam.sas";
%include "pgm/drivers/run_tfl.sas";
