/*---------------------------------------------------------------------------
  90_run_all.sas - the production driver.

  Runs the study end to end in a clean session. The order below is maintained
  by hand and is the single place the execution sequence is written down.

  Deliberately correct here: RISK006 must stay silent on a well-ordered
  driver, and the near-miss fixture is where the wrong order is tested.

  Note that 91_adhoc_review.sas is not included. It is a one-off and is not
  part of the production run.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";

/*---- SDTM ----*/
%include "programs/01_sdtm_dm.sas";
%include "programs/02_sdtm_ae.sas";
%include "programs/03_sdtm_vs.sas";
%include "programs/04_sdtm_lb.sas";
%include "programs/05_sdtm_ex.sas";

/*---- ADaM. ADSL first: everything below joins to it. ----*/
%include "programs/10_adam_adsl.sas";
%include "programs/11_adam_adae.sas";
%include "programs/12_adam_advs.sas";
%include "programs/13_adam_adlb.sas";
%include "programs/14_adam_adtte.sas";

/*---- QC. Runs before the outputs so a failed comparison stops the run
       before anything is released. ----*/
%include "programs/30_qc_adsl.sas";
%include "programs/31_qc_adae.sas";

/*---- Tables and listings ----*/
%include "programs/20_tlf_demog.sas";
%include "programs/21_tlf_ae_summary.sas";
%include "programs/22_tlf_lb_shift.sas";
%include "programs/23_listing_ae.sas";

%put NOTE: ABC-001 production run complete for data cut &dcut;
