/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : run_sdtm.sas
  Purpose  : Build every SDTM domain, in dependency order.
  Author   : Statistical Programming
  Created  : 2023-07-18
  ----------------------------------------------------------------------------
  DM first: every other domain merges USUBJID from it. Trial design last,
  because it depends on nothing and is the least likely to need a rerun.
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
