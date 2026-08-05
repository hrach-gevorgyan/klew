/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_t_14_1_03_demog.sas
  Purpose  : Independent check of table 14.1.3, Demographic and Baseline
             Characteristics.
  Inputs   : ADAM.ADSL
  Output   : qc/compare/qc_t_14_1_03_demog.lst
  Author   : Statistical Programming (QC)
  Created  : 2023-12-11
  ----------------------------------------------------------------------------
  A table QC compares numbers, not datasets: the production program's output
  is an RTF file, so the statistics are recomputed here and compared against
  the results dataset the production program left behind.
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adsl, minobs=1);

proc means data = adam.adsl (where = (SAFFL = "Y")) noprint;
   class TRT01PN;
   var AGE WEIGHTBL HEIGHTBL BMIBL BASESSS;
   output out = qc.t_14_1_03 n = n_age n_wt n_ht n_bmi n_sss
                             mean = m_age m_wt m_ht m_bmi m_sss
                             std = s_age s_wt s_ht s_bmi s_sss;
run;

/* Counts by category, which the means procedure does not give. */
proc freq data = adam.adsl (where = (SAFFL = "Y")) noprint;
   tables TRT01PN * SEX      / out = qc.t_14_1_03_sex   (drop = percent);
   tables TRT01PN * AGEGR1   / out = qc.t_14_1_03_age   (drop = percent);
   tables TRT01PN * RACE     / out = qc.t_14_1_03_race  (drop = percent);
run;

ods listing file = "&root/qc/compare/qc_t_14_1_03_demog.lst";

proc compare base = tfl.t_14_1_03 compare = qc.t_14_1_03 listall;
run;

ods listing close;

%if &sysinfo = 0 %then %put NOTE: Table 14.1.3 QC passed.;
%else %put WARNING: Table 14.1.3 QC differences, SYSINFO=&sysinfo;
