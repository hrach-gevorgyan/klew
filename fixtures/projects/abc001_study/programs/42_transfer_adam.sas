/*---------------------------------------------------------------------------
  42_transfer_adam.sas — interim ADaM transfer to the sponsor.

  Produces : adam_transfer.xpt
  Reads    : adam.adsl, adam.adae, adam.adlb
  Spec     : transfer agreement section 2

  DELIBERATELY NOT IN THE DRIVER. This program exists, produces a deliverable,
  and 90_run_all.sas does not run it — so the transfer is built by hand every
  time and nothing in the study says so.

  That is the shape DEAD004 exists to find, and it is the failure mode worth
  showing: the file is here, it looks finished, and the deliverable in the
  output folder is from whenever somebody last remembered to run it.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adsl);

data work.xfer_adsl;
   set adam.adsl;
   keep STUDYID USUBJID SUBJID SITEID AGE AGEGR1 SEX RACE
        TRT01P TRT01PN SAFFL ITTFL PPROTFL RANDFL TRTSDT TRTEDT;
run;

data work.xfer_adae;
   set adam.adae;
   keep STUDYID USUBJID AESEQ AEDECOD AEBODSYS AESEV AESER TRTEMFL
        ASTDT AENDT ASTDY AENDY;
run;

data work.xfer_adlb;
   set adam.adlb;
   keep STUDYID USUBJID PARAMCD PARAM AVAL BASE CHG AVISITN AVISIT
        ANRIND ATOXGR;
run;

%export_transfer(ds=work.xfer_adsl, file=adsl);
%export_transfer(ds=work.xfer_adae, file=adae);
%export_transfer(ds=work.xfer_adlb, file=adlb);
