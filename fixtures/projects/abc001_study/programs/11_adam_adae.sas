/*---------------------------------------------------------------------------
  11_adam_adae.sas - adverse events analysis dataset.

  Produces : adam.adae
  Reads    : sdtm.ae, adam.adsl, ref.ae_soc_order
  Spec     : ADaM-IG 1.3 (OCCDS), SAP section 6.2

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=sdtm.ae);
%assert_exists(ds=adam.adsl);

/*---------------------------------------------------------------------------
  Bring treatment and the treatment-emergent window onto every AE record.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.ae_trt as
      select a.*,
             b.TRT01P, b.TRT01PN, b.TRT01A, b.TRT01AN,
             b.TRTSDT, b.TRTEDT, b.TRTEMW1, b.TRTEMW2,
             b.SAFFL, b.ITTFL, b.AGEGR1, b.AGEGR1N, b.SEX, b.RACEGR1
        from sdtm.ae as a
        inner join adam.adsl as b
          on a.USUBJID = b.USUBJID;
quit;

/*---------------------------------------------------------------------------
  Dates, study days and the treatment-emergent flag.
  ---------------------------------------------------------------------------*/

data work.ae_dates;
   set work.ae_trt;

   /* Partial onset dates impute to the first of the month; partial end dates
      to the last. An onset imputed earlier than first dose would wrongly make
      the event non-emergent, so the imputation is deliberately conservative
      in the direction that keeps the event in. */
   %dtc2dt_first(dtc=AESTDTC, out=ASTDT);
   %dtc2dt_last(dtc=AEENDTC,  out=AENDT);
   format ASTDT AENDT date9.;

   %studyday(refdt=TRTSDT, dt=ASTDT, out=ASTDY);
   %studyday(refdt=TRTSDT, dt=AENDT, out=AENDY);
   %durdays(start=ASTDT, end=AENDT, out=ADURN);

   length ADURU $8;
   if not missing(ADURN) then ADURU = "DAYS";

   %derive_trtemfl(astdt=ASTDT, tewin1=TRTEMW1, tewin2=TRTEMW2, out=TRTEMFL);

   /* An event with no usable onset date cannot be excluded on date grounds.
      SAP 6.2 says treat it as emergent rather than dropping it. */
   if missing(ASTDT) then TRTEMFL = "Y";
run;

/*---------------------------------------------------------------------------
  Analysis severity, relatedness and the derived flags the tables count.
  ---------------------------------------------------------------------------*/

data work.ae_flags;
   set work.ae_dates;

   length ASEV $10 AREL $20 AESERFL ARELFL ASEVFL AEDTHFL AEWDFL $1;

   ASEV  = AESEV;
   ASEVN = AESEVN;

   AREL = AEREL;
   if AREL in ("RELATED", "POSSIBLY RELATED", "PROBABLY RELATED", "DEFINITELY RELATED")
      then ARELFL = "Y";
   else ARELFL = "N";

   if AESER = "Y" then AESERFL = "Y";
   else AESERFL = "N";

   if ASEVN = 3 then ASEVFL = "Y";
   else ASEVFL = "N";

   if AESDTH = "Y" or AEOUT = "FATAL" then AEDTHFL = "Y";
   else AEDTHFL = "N";

   if AEACN = "DRUG WITHDRAWN" then AEWDFL = "Y";
   else AEWDFL = "N";
run;

/*---------------------------------------------------------------------------
  SOC display order. The dictionary order is alphabetical; the tables use the
  sponsor's standard order, which is a lookup, not a sort.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.ae_ordered as
      select a.*, coalesce(b.SOCORD, 999) as SOCORD
        from work.ae_flags as a
        left join ref.ae_soc_order as b
          on upcase(a.AEBODSYS) = upcase(b.SOC);
quit;

/*---------------------------------------------------------------------------
  Occurrence flags. AOCCFL marks one record per subject; AOCCPFL one per
  subject and preferred term; AOCCSFL one per subject and SOC. These are what
  every AE table counts, and getting them wrong double-counts subjects.
  ---------------------------------------------------------------------------*/

proc sort data=work.ae_ordered out=work.ae_occ;
   by USUBJID descending ASEVN ASTDT AEDECOD;
run;

data work.ae_occ;
   set work.ae_occ;
   by USUBJID;
   length AOCCFL $1;
   if first.USUBJID and TRTEMFL = "Y" then AOCCFL = "Y";
   else AOCCFL = "";
run;

proc sort data=work.ae_occ;
   by USUBJID AEBODSYS descending ASEVN ASTDT;
run;

data work.ae_occ;
   set work.ae_occ;
   by USUBJID AEBODSYS;
   length AOCCSFL $1;
   if first.AEBODSYS and TRTEMFL = "Y" then AOCCSFL = "Y";
   else AOCCSFL = "";
run;

proc sort data=work.ae_occ;
   by USUBJID AEBODSYS AEDECOD descending ASEVN ASTDT;
run;

data work.ae_occ;
   set work.ae_occ;
   by USUBJID AEBODSYS AEDECOD;
   length AOCCPFL $1;
   if first.AEDECOD and TRTEMFL = "Y" then AOCCPFL = "Y";
   else AOCCPFL = "";
run;

/*---------------------------------------------------------------------------
  Final ADAE.
  ---------------------------------------------------------------------------*/

proc sort data=work.ae_occ out=work.adae_pre;
   by USUBJID ASTDT AEDECOD;
run;

data adam.adae;
   set work.adae_pre;

   label USUBJID  = "Unique Subject Identifier"
         AEDECOD  = "Dictionary-Derived Term"
         AEBODSYS = "Body System or Organ Class"
         SOCORD   = "SOC Display Order"
         ASTDT    = "Analysis Start Date"
         ASTDY    = "Analysis Start Relative Day"
         AENDT    = "Analysis End Date"
         AENDY    = "Analysis End Relative Day"
         ADURN    = "Analysis Duration"
         ASEV     = "Analysis Severity"
         ASEVN    = "Analysis Severity (N)"
         AREL     = "Analysis Causality"
         TRTEMFL  = "Treatment Emergent Flag"
         AESERFL  = "Serious Event Flag"
         AEDTHFL  = "Fatal Event Flag"
         AEWDFL   = "Led to Withdrawal Flag"
         AOCCFL   = "1st Occurrence within Subject"
         AOCCSFL  = "1st Occurrence within SOC"
         AOCCPFL  = "1st Occurrence within Preferred Term";

   keep STUDYID USUBJID AESEQ TRT01P TRT01PN TRT01A TRT01AN
        SAFFL ITTFL AGEGR1 AGEGR1N SEX RACEGR1
        AETERM AEDECOD AEBODSYS AEBDSYCD SOCORD
        ASTDT ASTDY AENDT AENDY ADURN ADURU
        ASEV ASEVN AREL ARELFL AESER AESERFL ASEVFL AEDTHFL AEWDFL
        TRTEMFL AOCCFL AOCCSFL AOCCPFL AEOUT AEACN;
run;

%nobs(ds=adam.adae, out=n_ae);
%put NOTE: ADAE built with &n_ae records.;
