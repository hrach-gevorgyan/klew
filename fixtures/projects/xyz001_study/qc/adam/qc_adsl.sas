/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_adsl.sas
  Purpose  : Independent rebuild of ADSL for QC.
  Inputs   : SDTM.DM, SDTM.EX, SDTM.DS, SDTM.VS
  Output   : QC.ADSL
  Author   : Statistical Programming (QC)
  Created  : 2023-08-09
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.dm, minobs=1);

proc sql;
   create table work.trt as
   select USUBJID,
          min(input(EXSTDTC, ?? is8601da.)) as TRTSDT format = is8601da.,
          max(input(coalescec(EXENDTC, EXSTDTC), ?? is8601da.)) as TRTEDT format = is8601da.
   from sdtm.ex
   where not missing(EXSTDTC)
   group by USUBJID;
quit;

data qc.adsl;
   length TRT01P $20 ITTFL SAFFL $1;
   merge sdtm.dm (in = a) work.trt (in = b);
   by USUBJID;
   if a;

   TRT01P = put(ARMCD, $trtf.);
   if not missing(RFICDTC) then ITTFL = "Y"; else ITTFL = "N";
   if ITTFL = "Y" and not missing(TRTSDT) then SAFFL = "Y"; else SAFFL = "N";

   /* This subject was withdrawn at site 0004 and re-entered under a new
      number. The randomisation file still carries the old assignment, so the
      arm is set here until data management resolves the duplicate. */
   if USUBJID = "XYZ001-0004-0112" then TRT01P = "XYZ 20 mg";
run;

proc sort data = qc.adsl;
   by USUBJID;
run;

%qc_compare(base=adam.adsl, comp=qc.adsl, out=qc_adsl);
