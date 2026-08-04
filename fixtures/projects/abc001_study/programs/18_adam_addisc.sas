/*---------------------------------------------------------------------------
  18_adam_addisc.sas — ADDISC, disposition analysis dataset.

  Produces : adam.addisc
  Reads    : sdtm.ds, sdtm.mh, adam.adsl
  Spec     : ADaM-IG 1.3 (OCCDS), SAP section 9.7

  One row per subject per disposition event. Screen failures are carried
  through from SDTM DS: the disposition table reports them, and a dataset
  restricted to randomised subjects cannot produce the first row of it.

  Medical history is read only to flag subjects with a condition the SAP names
  as a stratification check. It contributes no rows.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=sdtm.ds);
%assert_exists(ds=adam.adsl);

proc sql;
   create table work.mh_flag as
      select distinct USUBJID, "Y" as MHCARDFL length=1
        from sdtm.mh
       where upcase(MHBODSYS) = "CARDIAC DISORDERS";
quit;

data work.ds_base;
   merge sdtm.ds(in=inds)
         adam.adsl(keep=USUBJID TRT01P TRT01PN ITTFL SAFFL RANDFL TRTSDT
                   in=insl);
   by USUBJID;
   if inds;

   /* A screen failure has no ADSL row, and that is correct rather than a
      join fault. Blanking the treatment columns says so; leaving them
      missing without a note reads as a lookup that quietly failed. */
   if not insl then do;
      length DISPGRP $40;
      DISPGRP = "Not randomised";
   end;
   else DISPGRP = "Randomised";
run;

data adam.addisc;
   merge work.ds_base(in=inds) work.mh_flag;
   by USUBJID;
   if inds;

   length PARAMCD $8 PARAM $80 AVALC $60;

   PARAMCD = "DISCONT";
   PARAM   = "Disposition Event";
   AVALC   = strip(DSDECOD);

   %dtc2dt(dtc=DSSTDTC, out=ADT);
   %studyday(refdt=TRTSDT, dt=ADT, out=ADY);

   length CMPLFL $1 DCSREAS $60;
   if AVALC = "COMPLETED" then CMPLFL = "Y";
   else DCSREAS = AVALC;
run;

%set_adam_labels(ds=adam.addisc);

proc sort data=adam.addisc;
   by USUBJID DSSEQ;
run;
