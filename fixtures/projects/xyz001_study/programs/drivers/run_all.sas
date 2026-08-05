/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : run_all.sas
  Purpose  : The production run. Everything from raw extract to CSR outputs.
  Author   : Statistical Programming
  Created  : 2023-11-27
  ----------------------------------------------------------------------------
  Submitted by the batch harness at each data cut. Nothing else is.
  ----------------------------------------------------------------------------*/

%include "config/00_setup.sas";
%include "config/01_libnames.sas";
%include "config/03_formats.sas";
%include "programs/sdtm/10_dm.sas";
%include "programs/sdtm/12_ae.sas";
%include "programs/sdtm/14_ex.sas";
%include "programs/sdtm/16_lb.sas";
%include "programs/sdtm/18_vs.sas";
%include "programs/sdtm/20_cm.sas";
%include "programs/sdtm/22_mh.sas";
%include "programs/sdtm/24_ds.sas";
%include "programs/sdtm/26_eg.sas";
%include "programs/sdtm/28_qs.sas";
%include "programs/sdtm/30_sc.sas";
%include "programs/sdtm/32_su.sas";
%include "programs/sdtm/34_pc.sas";
%include "programs/sdtm/36_sv.sas";
%include "programs/sdtm/40_trialdesign.sas";
%include "programs/sdtm/42_supp.sas";
%include "programs/adam/50_adsl.sas";
%include "programs/adam/52_adae.sas";
%include "programs/adam/54_adlb.sas";
%include "programs/adam/56_advs.sas";
%include "programs/adam/58_adqs.sas";
%include "programs/adam/60_adtte.sas";

/* The ECG table was added for the 2024 cut. It goes here so it appears in
   the log next to the other safety tables. */
%include "programs/tlf/t_14_3_13_ecg.sas";

%include "programs/adam/62_bds_builder.sas";
%include "programs/adam/66_adeg.sas";
%include "programs/adam/70_admh.sas";
%include "programs/adam/72_adcm.sas";
%include "programs/adam/64_adex.sas";
%include "config/02_options.sas";
%include "programs/tlf/t_14_1_01_disp.sas";
%include "programs/tlf/t_14_1_03_demog.sas";
%include "programs/tlf/t_14_3_01_aeover.sas";
%include "programs/tlf/t_14_3_02_aesoc.sas";
%include "programs/tlf/t_14_2_01_primary.sas";
%include "transfer/90_define.sas";
%include "transfer/92_xpt.sas";
