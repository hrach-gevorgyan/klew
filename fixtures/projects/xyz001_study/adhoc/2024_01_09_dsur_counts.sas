/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 2024_01_09_dsur_counts.sas
  Purpose  : Serious adverse event counts by SOC for the annual DSUR.
  Requested: Pharmacovigilance, 2024-01-09
  Author   : Statistical Programming
  ----------------------------------------------------------------------------
  One-off. The DSUR window is not a study visit window, so this does not reuse
  the TLF programs.
  ----------------------------------------------------------------------------*/

proc sql;
   create table work.dsur as
   select AEBODSYS, TRT01A, count(distinct USUBJID) as n_subj
   from adam.adae
   where TRTEMFL = "Y" and AESER = "Y"
     and ASTDT between "01JAN2023"d and "31DEC2023"d
   group by AEBODSYS, TRT01A;
quit;

proc print data = work.dsur noobs;
   title "XYZ001 DSUR serious adverse events, 2023";
run;
title;
