/*---------------------------------------------------------------------------
  90_run_all.sas - the production driver.

  Runs the study end to end in a clean session. The order below is maintained
  by hand and is the single place the execution sequence is written down.

  Deliberately correct here: RISK006 must stay silent on a well-ordered
  driver, and the near-miss fixture is where the wrong order is tested.

  Note that 91_adhoc_review.sas is not included. It is a one-off and is not
  part of the production run.

  Note also that 42_transfer_adam.sas is not included, and that one is not
  deliberate — see the comment above the transfer section.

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
%include "programs/06_sdtm_cm.sas";
%include "programs/07_sdtm_mh.sas";
%include "programs/08_sdtm_ds.sas";
%include "programs/09_sdtm_eg.sas";

/*---- ADaM. ADSL first: everything below joins to it. ----*/
%include "programs/10_adam_adsl.sas";
%include "programs/11_adam_adae.sas";
%include "programs/12_adam_advs.sas";
%include "programs/13_adam_adlb.sas";
%include "programs/14_adam_adtte.sas";
%include "programs/15_adam_adcm.sas";
%include "programs/16_adam_adex.sas";
%include "programs/17_adam_adeg.sas";
%include "programs/18_adam_addisc.sas";

/*---- QC. Runs before the outputs so a failed comparison stops the run
       before anything is released. ----*/
%include "programs/30_qc_adsl.sas";
%include "programs/31_qc_adae.sas";
%include "programs/32_qc_adex.sas";
%include "programs/33_qc_adeg.sas";
%include "programs/34_qc_disposition.sas";

/*---- Tables ----*/
%include "programs/20_tlf_demog.sas";
%include "programs/24_tlf_disposition.sas";
%include "programs/28_tlf_exposure.sas";
%include "programs/21_tlf_ae_summary.sas";
%include "programs/25_tlf_ae_sev.sas";
%include "programs/26_tlf_deaths.sas";
%include "programs/22_tlf_lb_shift.sas";
%include "programs/27_tlf_eg_qtc.sas";

/*---- Figures ----*/
%include "programs/29_figure_km_pfs.sas";

/*---- Listings ----*/
%include "programs/23_listing_ae.sas";
%include "programs/40_listing_conmeds.sas";
%include "programs/41_listing_dropout.sas";

/*---- Transfer.

   42_transfer_adam.sas is missing from this list and should not be. It was
   added for the interim transfer and never wired into the driver, so the
   transfer has been produced by hand every time since.

   Left as it is on purpose: this is what DEAD004 exists to catch, and a
   fixture where every program is reachable cannot test it.
   ----*/

%put NOTE: ABC-001 production run complete for data cut &dcut;
