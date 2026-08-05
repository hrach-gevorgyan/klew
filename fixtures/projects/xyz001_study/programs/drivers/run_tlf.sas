/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : run_tlf.sas
  Purpose  : Produce every table, listing and figure for the CSR.
  Author   : Statistical Programming
  Created  : 2023-11-27
  ----------------------------------------------------------------------------
  Output order follows the CSR, not the dependency order, because the reviewer
  reads the log alongside the report.
  ----------------------------------------------------------------------------*/

%include "config/00_setup.sas";
%include "config/01_libnames.sas";
%include "config/03_formats.sas";
%include "config/02_options.sas";
%include "programs/tlf/t_14_1_01_disp.sas";
%include "programs/tlf/t_14_1_02_scrnfail.sas";
%include "programs/tlf/t_14_1_03_demog.sas";
%include "programs/tlf/t_14_1_04_medhist.sas";
%include "programs/tlf/t_14_1_05_prevmed.sas";
%include "programs/tlf/t_14_1_06_conmed.sas";
%include "programs/tlf/t_14_1_07_expo.sas";
%include "programs/tlf/t_14_1_08_compl.sas";
%include "programs/tlf/t_14_1_09_devi.sas";
%include "programs/tlf/t_14_1_11_country.sas";
%include "programs/tlf/t_14_2_01_primary.sas";
%include "programs/tlf/t_14_2_02_byvisit.sas";
%include "programs/tlf/t_14_2_03_respond.sas";
%include "programs/tlf/t_14_2_04_ttr.sas";
%include "programs/tlf/t_14_2_05_subgrp.sas";
%include "programs/tlf/t_14_2_06_pp.sas";
%include "programs/tlf/t_14_2_07_sens.sas";
%include "programs/tlf/t_14_3_01_aeover.sas";
%include "programs/tlf/t_14_3_02_aesoc.sas";
%include "programs/tlf/t_14_3_03_aesev.sas";
%include "programs/tlf/t_14_3_04_aerel.sas";
%include "programs/tlf/t_14_3_05_aeser.sas";
%include "programs/tlf/t_14_3_06_aedisc.sas";
%include "programs/tlf/t_14_3_07_death.sas";
%include "programs/tlf/t_14_3_08_labchem.sas";
%include "programs/tlf/t_14_3_09_labshift.sas";
%include "programs/tlf/t_14_3_10_labhaem.sas";
%include "programs/tlf/t_14_3_11_labtox.sas";
%include "programs/tlf/t_14_3_12_vitals.sas";
%include "programs/tlf/t_14_3_13_ecg.sas";
%include "programs/tlf/t_14_3_14_qtcf.sas";
%include "programs/tlf/t_14_3_16_hylaw.sas";
%include "programs/tlf/t_14_3_17_aesi.sas";
%include "programs/tlf/l_16_2_01_disp.sas";
%include "programs/tlf/l_16_2_02_devi.sas";
%include "programs/tlf/l_16_2_03_excl.sas";
%include "programs/tlf/l_16_2_04_demog.sas";
%include "programs/tlf/l_16_2_05_compl.sas";
%include "programs/tlf/l_16_2_06_ae.sas";
%include "programs/tlf/l_16_2_07_death.sas";
%include "programs/tlf/l_16_2_08_lab.sas";
%include "programs/tlf/f_15_01_flow.sas";
%include "programs/tlf/f_15_02_lsmean.sas";
%include "programs/tlf/f_15_03_km.sas";
%include "programs/tlf/f_15_04_forest.sas";
%include "programs/tlf/f_15_05_dili.sas";
