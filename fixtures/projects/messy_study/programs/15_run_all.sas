/*----------------------------------------------------------------------
  Driver. Includes every program in order. A file that reads as one
  program but is really the whole project's control flow.
  ----------------------------------------------------------------------*/

%include "macros/mstd_setup.sas";

%include "programs/01_sdtm_dm.sas";
%include "programs/02_sdtm_ae.sas";
%include "programs/03_sdtm_vs.sas";
%include "programs/04_sdtm_lb.sas";
%include "programs/05_adam_adsl.sas";
%include "programs/06_adam_adae.sas";
%include "programs/07_adam_advs.sas";
%include "programs/08_adam_adlb.sas";
%include "programs/09_adam_adtte.sas";
%include "programs/10_tlf_demographics.sas";
%include "programs/11_tlf_ae_summary.sas";
%include "programs/12_tlf_vs_shift.sas";
%include "programs/13_listing_ae.sas";
%include "programs/14_qc_adsl.sas";

/* Outside the project boundary: exists on a shared drive, not in this repo.
   Must be marked external and not followed. */
%include "\\fileserver\global\macros\archive_outputs.sas";
