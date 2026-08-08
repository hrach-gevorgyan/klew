/****************************************************************************/
/* 90_run_all.sas                                                            */
/* Production driver, in dependency order.                                   */
/****************************************************************************/

%include "01_sdtm_dm.sas";
%include "02_sdtm_ae.sas";
%include "03_sdtm_lb.sas";
%include "10_adam_adsl.sas";
%include "11_adam_adae.sas";
%include "12_adam_adlb.sas";
%include "20_tlf_demog.sas";
