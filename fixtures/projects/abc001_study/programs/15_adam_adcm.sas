/*---------------------------------------------------------------------------
  15_adam_adcm.sas — ADCM, concomitant medications analysis dataset.

  Produces : adam.adcm
  Reads    : sdtm.cm, adam.adsl
  Spec     : ADaM-IG 1.3 (OCCDS), SAP section 9.4

  Prior versus concomitant is decided by the medication's own window against
  the treatment window, not by which visit it was recorded at. A medication
  started before first dose and still running afterwards is both, and both
  flags are set — the SAP counts it in both tables and expects the totals not
  to add up to the number of medications.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_derive_shared.sas";

%assert_exists(ds=sdtm.cm);
%assert_exists(ds=adam.adsl);

%add_trt(data=sdtm.cm, out=work.cm_trt, adsl=adam.adsl);

data work.cm_dates;
   set work.cm_trt;

   %dtc2dt_first(dtc=CMSTDTC, out=ASTDT);
   %dtc2dt_last(dtc=CMENDTC, out=AENDT);

   %studyday(refdt=TRTSDT, dt=ASTDT, out=ASTDY);
   %studyday(refdt=TRTSDT, dt=AENDT, out=AENDY);

   /* An ongoing medication has no end date. Treating that as "ended before
      first dose" would file every ongoing prior medication as prior only,
      which is the wrong answer in the direction that hides exposure. */
   if CMENRTPT = "ONGOING" and missing(AENDT) then __open = 1;
   else __open = 0;
run;

data adam.adcm;
   set work.cm_dates;
   length PRIORFL $1 CMONTRT $1 APERIOD 8 APERIODC $20;

   if not missing(ASTDT) and not missing(TRTSDT) and ASTDT < TRTSDT
      then PRIORFL = "Y";

   if __open then do;
      if not missing(ASTDT) and not missing(TRTEDT) and ASTDT <= TRTEDT
         then CMONTRT = "Y";
   end;
   else do;
      if not missing(AENDT) and not missing(TRTSDT)
         and AENDT >= TRTSDT and ASTDT <= TRTEDT then CMONTRT = "Y";
   end;

   if CMONTRT = "Y" then do;
      APERIOD  = 1;
      APERIODC = "Treatment";
   end;
   else if PRIORFL = "Y" then do;
      APERIOD  = 0;
      APERIODC = "Prior";
   end;

   drop __open;
run;

%set_adam_labels(ds=adam.adcm);

proc sort data=adam.adcm;
   by USUBJID ASTDY CMSEQ;
run;
