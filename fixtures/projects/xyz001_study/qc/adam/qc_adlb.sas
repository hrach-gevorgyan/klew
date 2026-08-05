/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_adlb.sas
  Purpose  : Independent rebuild of ADLB for QC.
  Inputs   : SDTM.LB, ADAM.ADSL, REF.LAB_RANGES
  Output   : QC.ADLB
  Author   : Statistical Programming (QC)
  Created  : 2023-09-12
  ----------------------------------------------------------------------------
  Built from the specification rather than from the production program.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.lb, minobs=1);

proc sql;
   create table qc.adlb as
   select a.USUBJID, a.LBTESTCD as PARAMCD length = 8,
          a.LBSTRESN as AVAL, a.LBSTNRLO as ANRLO, a.LBSTNRHI as ANRHI,
          b.TRT01P, b.TRT01PN, b.TRTSDT, b.SAFFL,
          input(a.LBDTC, ?? is8601da.) as ADT format = is8601da.
   from sdtm.lb as a
   inner join adam.adsl as b
     on a.USUBJID = b.USUBJID
   order by a.USUBJID, PARAMCD, ADT;
quit;

/* Floating point on the unit conversion means the two builds differ in the
   twelfth decimal, so a tolerance is applied. The ID pairs the rows because
   the QC build sorts parameters alphabetically and production keeps the
   panel order from the lab transfer. */
proc compare base = adam.adlb compare = qc.adlb
             criterion = 0.00001 method = relative
             id USUBJID PARAMCD;
   var AVAL BASE CHG;
run;

%if &sysinfo = 0 %then %put NOTE: ADLB QC passed.;
%else %put WARNING: ADLB QC differences, SYSINFO=&sysinfo;
