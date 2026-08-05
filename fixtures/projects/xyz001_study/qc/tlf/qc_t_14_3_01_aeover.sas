/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_t_14_3_01_aeover.sas
  Purpose  : Independent check of table 14.3.1, Overview of Adverse Events.
  Inputs   : ADAM.ADAE, ADAM.ADSL
  Output   : qc/compare/qc_t_14_3_01_aeover.lst
  Author   : Statistical Programming (QC)
  Created  : 2023-12-14
  ----------------------------------------------------------------------------
  Subject counts, not event counts. The distinction is the whole table: a
  subject with four headaches is one subject with an adverse event, and a
  QC that counts events agrees with a production program that counts events
  while both are wrong.
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adae, minobs=1);

proc sql;
   create table qc.t_14_3_01 as
   select TRT01PN,
          count(distinct case when TRTEMFL = "Y" then USUBJID end) as N_ANY,
          count(distinct case when TRTEMFL = "Y" and AESER = "Y" then USUBJID end) as N_SER,
          count(distinct case when TRTEMFL = "Y" and AESEV = "SEVERE" then USUBJID end) as N_SEV,
          count(distinct case when TRTEMFL = "Y" and AEREL in ("POSSIBLY", "PROBABLY", "RELATED")
                              then USUBJID end) as N_REL
   from adam.adae
   group by TRT01PN;
quit;

ods listing file = "&root/qc/compare/qc_t_14_3_01_aeover.lst";

proc compare base = tfl.t_14_3_01 compare = qc.t_14_3_01 listall;
run;

ods listing close;
