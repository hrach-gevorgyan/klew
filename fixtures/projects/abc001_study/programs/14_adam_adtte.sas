/*---------------------------------------------------------------------------
  14_adam_adtte.sas - time-to-event analysis dataset.

  Produces : adam.adtte
  Reads    : adam.adsl, adam.adae, sdtm.ds
  Spec     : ADaM-IG 1.3 (TTE), SAP section 7

  The event source is selected at run time from a control table, because the
  primary endpoint changed at amendment 2 and the study runs both definitions
  side by side. Klew cannot resolve &evtsrc statically, and should say so
  rather than guess.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";

%assert_exists(ds=adam.adsl);

/* The endpoint definition in force for this run. Amendment 2 replaced the
   original composite; both remain in the control table so a sensitivity
   analysis can reproduce either. */
proc sql noprint;
   select SOURCE_DS into :evtsrc trimmed
     from ref.endpoint_control
    where ENDPOINT = "PFS" and ACTIVE = "Y";
quit;

%put NOTE: time-to-event source dataset is &evtsrc;

data work.tte_events;
   set &evtsrc;
   where EVENTFL = "Y";
run;

/*---------------------------------------------------------------------------
  Censoring. A subject with no event is censored at last contact, and the
  censoring reason is recorded because the reviewer will ask.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.lastcontact as
      select USUBJID, max(ADT) as LASTDT format=date9.
        from adam.adae
       group by USUBJID;
quit;

data work.tte_base;
   merge adam.adsl        (in=a keep=USUBJID TRT01P TRT01PN TRT01A TRT01AN
                                     ITTFL SAFFL TRTSDT TRTEDT EOSDT DTHDT
                                     AGEGR1 AGEGR1N SEX RACEGR1)
         work.tte_events  (in=b keep=USUBJID ADT rename=(ADT=EVNTDT))
         work.lastcontact;
   by USUBJID;
   if a and ITTFL = "Y";

   length PARAM $60 PARAMCD $8 EVNTDESC CNSDTDSC $80;

   PARAM   = "Progression-Free Survival (months)";
   PARAMCD = "PFS";

   if b and not missing(EVNTDT) then do;
      ADT      = EVNTDT;
      CNSR     = 0;
      EVNTDESC = "Disease progression or death";
      CNSDTDSC = "";
   end;
   else if not missing(DTHDT) then do;
      ADT      = DTHDT;
      CNSR     = 0;
      EVNTDESC = "Death from any cause";
      CNSDTDSC = "";
   end;
   else do;
      ADT      = coalesce(LASTDT, EOSDT, TRTEDT);
      CNSR     = 1;
      EVNTDESC = "";
      if      ADT = LASTDT then CNSDTDSC = "Last assessment";
      else if ADT = EOSDT  then CNSDTDSC = "End of study";
      else                      CNSDTDSC = "Last dose";
   end;
   format ADT date9.;

   /* Time in months, which is what the SAP reports. Days are kept because
      the log-rank test is run on days. */
   if nmiss(ADT, TRTSDT) = 0 then do;
      AVALDY = ADT - TRTSDT + 1;
      AVAL   = AVALDY / 30.4375;
   end;
   else do;
      AVALDY = .;
      AVAL   = .;
   end;

   STARTDT = TRTSDT;
   format STARTDT date9.;
run;

/* A subject with no usable date contributes nothing and must not silently
   become a zero-time event. */
data work.adtte_pre;
   set work.tte_base;
   if missing(AVAL) then do;
      put "WARNING: no analysis date for " USUBJID= "; excluded from PFS.";
      delete;
   end;
run;

/*---------------------------------------------------------------------------
  Kaplan-Meier and Cox, run here so the numbers travel with the dataset.
  ---------------------------------------------------------------------------*/

%km_estimates(data=work.adtte_pre, time=AVAL, censor=CNSR,
              by=TRT01PN, out=work.km_pfs);

%cox_model(data=work.adtte_pre, time=AVAL, censor=CNSR,
           trt=TRT01PN, covars=AGEGR1N SEX, strata=, out=work.cox_pfs);

/*---------------------------------------------------------------------------
  Final ADTTE.
  ---------------------------------------------------------------------------*/

proc sort data=work.adtte_pre out=work.adtte_sorted;
   by USUBJID PARAMCD;
run;

data adam.adtte;
   set work.adtte_sorted;

   label PARAM    = "Parameter"
         PARAMCD  = "Parameter Code"
         AVAL     = "Analysis Value (months)"
         AVALDY   = "Analysis Value (days)"
         CNSR     = "Censor"
         EVNTDESC = "Event Description"
         CNSDTDSC = "Censoring Description"
         STARTDT  = "Time-to-Event Origin Date"
         ADT      = "Analysis Date";

   keep STUDYID USUBJID TRT01P TRT01PN TRT01A TRT01AN ITTFL SAFFL
        AGEGR1 AGEGR1N SEX RACEGR1
        PARAM PARAMCD AVAL AVALDY CNSR EVNTDESC CNSDTDSC STARTDT ADT;
run;

%nobs(ds=adam.adtte, out=n_tte);
%put NOTE: ADTTE built with &n_tte subjects.;
