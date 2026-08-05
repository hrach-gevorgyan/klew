/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : run_qc.sas
  Purpose  : Run every independent rebuild and its comparison.
  Author   : Statistical Programming (QC)
  Created  : 2023-12-18
  ----------------------------------------------------------------------------
  Submitted after run_all.sas has finished, never alongside it. Each rebuild
  reads the production dataset it is checking, so a QC run that overlaps a
  production run compares against something half written.

  SDTM first, then ADaM, then the tables — the same order the production run
  builds them in, so a difference is found at the level it was introduced
  rather than three layers downstream.
  ----------------------------------------------------------------------------*/

%include "config/00_setup.sas";
%include "config/01_libnames.sas";
%include "config/03_formats.sas";

/* SDTM */
%include "qc/sdtm/qc_dm.sas";
%include "qc/sdtm/qc_ae.sas";
%include "qc/sdtm/qc_ex.sas";

/* ADaM */
%include "qc/adam/qc_adsl.sas";
%include "qc/adam/qc_adae.sas";
%include "qc/adam/qc_adlb.sas";
%include "qc/adam/qc_advs.sas";

/* Tables */
%include "qc/tlf/qc_t_14_1_03_demog.sas";
%include "qc/tlf/qc_t_14_3_01_aeover.sas";
