/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : run_adam.sas
  Purpose  : Build every ADaM dataset, in dependency order.
  Author   : Statistical Programming
  Created  : 2023-09-29
  ----------------------------------------------------------------------------
  ADSL first, without exception: every BDS dataset merges treatment, dates and
  population flags from it, and a BDS built against a stale ADSL is wrong in a
  way no compare against the previous run will show.
  ----------------------------------------------------------------------------*/

%include "config/00_setup.sas";
%include "config/01_libnames.sas";
%include "config/03_formats.sas";
%include "programs/adam/50_adsl.sas";
%include "programs/adam/52_adae.sas";
%include "programs/adam/54_adlb.sas";
%include "programs/adam/56_advs.sas";
%include "programs/adam/58_adqs.sas";
%include "programs/adam/60_adtte.sas";
%include "programs/adam/62_bds_builder.sas";
%include "programs/adam/64_adex.sas";
%include "programs/adam/66_adeg.sas";
%include "programs/adam/70_admh.sas";
%include "programs/adam/72_adcm.sas";
