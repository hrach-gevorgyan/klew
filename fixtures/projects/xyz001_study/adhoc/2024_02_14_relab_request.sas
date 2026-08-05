/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 2024_02_14_relab_request.sas
  Purpose  : Rebuild ADLB after the central lab reissued the February transfer
             with corrected units for the chemistry panel.
  Requested: Medical Monitor, 2024-02-14
  Author   : Statistical Programming
  ----------------------------------------------------------------------------
  Run by hand against the corrected transfer while the formal rerun was
  scheduled. Kept for the audit trail.
  ----------------------------------------------------------------------------*/

libname fix "C:\temp\xyz001_relab" access = readonly;

proc sql;
   create table work.corrected as
   select a.*, b.corrected_value
   from sdtm.lb as a
   left join fix.chem_corrections as b
     on a.USUBJID = b.usubjid and a.LBTESTCD = b.lbtestcd and a.LBDTC = b.lbdtc;
quit;

data adam.adlb;
   set work.corrected;
   if not missing(corrected_value) then AVAL = corrected_value;
   drop corrected_value;
run;

proc export data = adam.adlb
            outfile = "C:\temp\xyz001_relab\adlb_corrected.csv"
            dbms = csv replace;
run;
