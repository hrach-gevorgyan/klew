/*****************************************************************************/
/* run_tfl.sas - Batch driver for tables, listings and figures.            */
/* Every program here only reads ADaM, so the order is the shells' own     */
/* section numbering (14.1, then 14.2, then 14.3, then 16) rather than any  */
/* dependency between them.                                                */
/*****************************************************************************/

%include "pgm/tfl/t_14_1_1_disposition.sas";
%include "pgm/tfl/t_14_1_2_demog.sas";
%include "pgm/tfl/t_14_1_4_popn.sas";

%include "pgm/tfl/t_14_2_1_pfs.sas";
%include "pgm/tfl/f_14_2_1_km_pfs.sas";
%include "pgm/tfl/t_14_2_2_os.sas";
%include "pgm/tfl/f_14_2_2_km_os.sas";
%include "pgm/tfl/t_14_2_3_orr.sas";
%include "pgm/tfl/t_14_2_4_dor.sas";
%include "pgm/tfl/t_14_2_5_subgroup_pfs.sas";
%include "pgm/tfl/f_14_2_5_forest_pfs.sas";
%include "pgm/tfl/t_14_2_6_bestchg.sas";
%include "pgm/tfl/f_14_2_6_waterfall.sas";

%include "pgm/tfl/t_14_3_1_ae_overall.sas";
%include "pgm/tfl/t_14_3_2_ae_socpt.sas";
%include "pgm/tfl/t_14_3_3_ae_grade.sas";
%include "pgm/tfl/t_14_3_4_ae_related.sas";
%include "pgm/tfl/t_14_3_5_ae_serious.sas";
%include "pgm/tfl/t_14_3_6_ae_discont.sas";
%include "pgm/tfl/t_14_3_7_deaths.sas";
%include "pgm/tfl/t_14_3_8_lab_shift.sas";
%include "pgm/tfl/t_14_3_9_vs_summary.sas";
%include "pgm/tfl/t_14_3_10_ecg_qtc.sas";

%include "pgm/tfl/l_16_2_1_discont.sas";
%include "pgm/tfl/l_16_2_4_1_conmeds.sas";
%include "pgm/tfl/l_16_2_7_1_sae.sas";
%include "pgm/tfl/l_16_2_7_2_deaths.sas";
%include "pgm/tfl/l_16_2_9_narrative_data.sas";
