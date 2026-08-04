/*---------------------------------------------------------------------------
  16_adam_adex.sas — ADEX, exposure analysis dataset.

  Produces : adam.adex
  Reads    : sdtm.ex, adam.adsl
  Spec     : ADaM-IG 1.3 (BDS), SAP section 9.5

  One row per subject per dosing interval, plus one summary row per subject
  carrying total exposure and dose intensity. The summary row is what the
  exposure table reads; the interval rows are what a query about a specific
  interruption is answered from, and dropping them would make the summary
  unauditable.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_derive_shared.sas";

%assert_exists(ds=sdtm.ex);
%assert_exists(ds=adam.adsl);

%add_trt(data=sdtm.ex, out=work.ex_trt, adsl=adam.adsl);

data work.ex_intervals;
   set work.ex_trt;
   length PARAMCD $8 PARAM $80;

   %dtc2dt_first(dtc=EXSTDTC, out=ASTDT);
   %dtc2dt_last(dtc=EXENDTC, out=AENDT);
   %studyday(refdt=TRTSDT, dt=ASTDT, out=ASTDY);
   %studyday(refdt=TRTSDT, dt=AENDT, out=AENDY);
   %durdays(start=ASTDT, end=AENDT, out=EXDURD);

   PARAMCD = "EXDOSE";
   PARAM   = "Dose administered in interval (mg)";
   AVAL    = EXDOSE;

   /* Cumulative dose over the interval, not the per-administration dose. A
      subject on 50 mg for 84 days received 4,200 mg, and the exposure table
      is written in cumulative terms. */
   if not missing(EXDOSE) and not missing(EXDURD) then CUMDOSE = EXDOSE * EXDURD;
run;

proc sql;
   create table work.ex_total as
      select USUBJID,
             sum(EXDURD)  as TOTDURD,
             sum(CUMDOSE) as TOTDOSE
        from work.ex_intervals
       group by USUBJID;
quit;

data work.ex_summary;
   merge adam.adsl(keep=USUBJID TRT01P TRT01PN TRTSDT TRTEDT SAFFL in=insl)
         work.ex_total(in=inex);
   by USUBJID;
   if insl and inex;

   length PARAMCD $8 PARAM $80;

   PARAMCD = "EXDURTOT";
   PARAM   = "Total treatment duration (days)";
   AVAL    = TOTDURD;
   output;

   PARAMCD = "EXCUMDOS";
   PARAM   = "Cumulative dose (mg)";
   AVAL    = TOTDOSE;
   output;

   /* Dose intensity is what was taken over what was planned. The planned
      figure comes from the arm, so a subject with no arm has no intensity —
      missing rather than zero, which would read as "took nothing". */
   PARAMCD = "EXDOSINT";
   PARAM   = "Dose intensity (%)";
   if TRT01PN in (2, 3) and TOTDURD > 0 then do;
      __planned = ifn(TRT01PN = 2, 50, 100) * TOTDURD;
      if __planned > 0 then AVAL = 100 * TOTDOSE / __planned;
   end;
   else call missing(AVAL);
   output;

   drop __planned TOTDURD TOTDOSE;
run;

data adam.adex;
   set work.ex_intervals work.ex_summary;
   by USUBJID;
run;

%set_adam_labels(ds=adam.adex);

proc sort data=adam.adex;
   by USUBJID PARAMCD ASTDY;
run;
