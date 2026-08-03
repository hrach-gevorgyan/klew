/*---------------------------------------------------------------------------
  10_adam_adsl.sas - subject-level analysis dataset.

  Produces : adam.adsl
  Reads    : sdtm.dm, sdtm.ex, sdtm.ae, raw.deviations, raw.disposition
  Spec     : ADaM-IG 1.3, SAP section 4

  ADSL is the spine of the study. Every BDS dataset joins to it for treatment,
  population flags and reference dates, so a defect here reaches every table.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";

%assert_exists(ds=sdtm.dm);
%assert_exists(ds=sdtm.ex);

/*---------------------------------------------------------------------------
  Exposure: first dose, last dose, cumulative dose and days on treatment.
  ---------------------------------------------------------------------------*/

data work.ex_dates;
   set sdtm.ex;
   %dtc2dt_first(dtc=EXSTDTC, out=__exstdt);
   %dtc2dt_last(dtc=EXENDTC, out=__exendt);
   if missing(__exendt) then __exendt = __exstdt;
   __days = __exendt - __exstdt + 1;
   __cumdose = EXDOSE * __days;
run;

proc sql;
   create table work.exposure as
      select USUBJID,
             min(__exstdt)  as TRTSDT  format=date9.,
             max(__exendt)  as TRTEDT  format=date9.,
             sum(__days)    as EXPDAYS,
             sum(__cumdose) as CUMDOSE,
             max(EXDOSE)    as MAXDOSE
        from work.ex_dates
       where EXDOSE > 0
       group by USUBJID;
quit;

/*---------------------------------------------------------------------------
  Disposition: completion status and reason for discontinuation.
  ---------------------------------------------------------------------------*/

proc sort data=raw.disposition out=work.disp;
   by subjid;
run;

data work.disp_flags;
   set work.disp;
   length USUBJID $40 EOSSTT DCSREAS DCTREAS $60 COMPFL $1;
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));

   EOSSTT  = upcase(eosstt);
   DCSREAS = upcase(dcsreas);
   DCTREAS = upcase(dctreas);

   if EOSSTT = "COMPLETED" then COMPFL = "Y";
   else COMPFL = "N";

   %dtc2dt(dtc=eosdtc, out=EOSDT);
   format EOSDT date9.;

   keep USUBJID EOSSTT DCSREAS DCTREAS COMPFL EOSDT;
run;

/*---------------------------------------------------------------------------
  Protocol deviations: a major deviation excludes a subject from per-protocol.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.deviations as
      select catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.))
                as USUBJID length=40,
             max(case when upcase(dvsev) = "MAJOR" then "Y" else "N" end)
                as MAJORDV length=1
        from raw.deviations
       group by 1;
quit;

/*---------------------------------------------------------------------------
  Any adverse event at all, for the disposition table denominators.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.anyae as
      select USUBJID,
             count(*) as NAE,
             max(case when AESER = "Y" then 1 else 0 end) as ANYSER
        from sdtm.ae
       group by USUBJID;
quit;

/*---------------------------------------------------------------------------
  Assembly.
  ---------------------------------------------------------------------------*/

data work.adsl_pre;
   merge sdtm.dm       (in=indm)
         work.exposure (in=inex)
         work.disp_flags
         work.deviations
         work.anyae;
   by USUBJID;
   if indm;

   length TRT01P TRT01A $40 RANDFL SAFFL ITTFL PPROTFL DTHFL1 $1
          AGEGR1 $16 RACEGR1 $40 SEXGR1 $10;

   /*---- Treatment ----*/
   TRT01P = ARM;
   select (ARMCD);
      when ("PBO")  TRT01PN = 1;
      when ("A50")  TRT01PN = 2;
      when ("A100") TRT01PN = 3;
      otherwise     TRT01PN = .;
   end;

   TRT01A = ACTARM;
   select (ACTARMCD);
      when ("PBO")  TRT01AN = 1;
      when ("A50")  TRT01AN = 2;
      when ("A100") TRT01AN = 3;
      otherwise     TRT01AN = .;
   end;

   /*---- Reference dates ----*/
   %dtc2dt(dtc=RFSTDTC, out=RFSTDT);
   %dtc2dt(dtc=RFENDTC, out=RFENDT);
   %dtc2dt(dtc=BRTHDTC, out=BRTHDT);
   %dtc2dt(dtc=DTHDTC,  out=DTHDT);
   format RFSTDT RFENDT BRTHDT DTHDT TRTSDT TRTEDT date9.;

   /*---- Populations ----*/
   if ARMCD not in ("SCRNFAIL", "") then RANDFL = "Y";
   else RANDFL = "N";

   %derive_saffl(dosed=EXPDAYS, randfl=RANDFL, out=SAFFL);
   %derive_ittfl(randfl=RANDFL, out=ITTFL);
   %derive_pprotfl(ittfl=ITTFL, majordv=MAJORDV, expdays=EXPDAYS,
                   minexp=28, out=PPROTFL);

   /*---- Subgrouping used by the demography table ----*/
   %agegroup(age=AGE, grpn=AGEGR1N, grp=AGEGR1);

   select (RACE);
      when ("WHITE") do;
         RACEGR1N = 1; RACEGR1 = "White";
      end;
      when ("BLACK OR AFRICAN AMERICAN") do;
         RACEGR1N = 2; RACEGR1 = "Black or African American";
      end;
      when ("ASIAN") do;
         RACEGR1N = 3; RACEGR1 = "Asian";
      end;
      otherwise do;
         RACEGR1N = 4; RACEGR1 = "Other";
      end;
   end;

   if SEX = "M" then do;
      SEXGR1N = 1; SEXGR1 = "Male";
   end;
   else if SEX = "F" then do;
      SEXGR1N = 2; SEXGR1 = "Female";
   end;
   else do;
      SEXGR1N = 3; SEXGR1 = "Unknown";
   end;

   /*---- Treatment-emergent window, consumed by ADAE ----*/
   %te_window(trtsdt=TRTSDT, trtedt=TRTEDT, followup=30,
              startvar=TRTEMW1, endvar=TRTEMW2);
   format TRTEMW1 TRTEMW2 date9.;

   /*---- Death ----*/
   if not missing(DTHDT) then DTHFL1 = "Y";
   else DTHFL1 = "N";

   if nmiss(DTHDT, TRTSDT) = 0 then DTHADY = DTHDT - TRTSDT + 1;

   /*---- Exposure summaries ----*/
   if missing(EXPDAYS) then EXPDAYS = 0;
   if missing(CUMDOSE) then CUMDOSE = 0;
   if missing(NAE)     then NAE     = 0;
   if missing(ANYSER)  then ANYSER  = 0;

   /* Average daily dose is undefined with no exposure. Leaving it missing is
      correct, and every table treats it that way. */
   if EXPDAYS > 0 then AVGDD = CUMDOSE / EXPDAYS;
   else AVGDD = .;
run;

/*---------------------------------------------------------------------------
  Final ADSL, sorted and labelled before the permanent write.
  ---------------------------------------------------------------------------*/

proc sort data=work.adsl_pre out=work.adsl_sorted;
   by USUBJID;
run;

data adam.adsl;
   set work.adsl_sorted;

   label STUDYID = "Study Identifier"
         USUBJID = "Unique Subject Identifier"
         SUBJID  = "Subject Identifier for the Study"
         SITEID  = "Study Site Identifier"
         AGE     = "Age"
         AGEU    = "Age Units"
         AGEGR1  = "Pooled Age Group 1"
         AGEGR1N = "Pooled Age Group 1 (N)"
         SEX     = "Sex"
         RACE    = "Race"
         RACEGR1 = "Pooled Race Group 1"
         ETHNIC  = "Ethnicity"
         COUNTRY = "Country"
         TRT01P  = "Planned Treatment for Period 01"
         TRT01PN = "Planned Treatment for Period 01 (N)"
         TRT01A  = "Actual Treatment for Period 01"
         TRT01AN = "Actual Treatment for Period 01 (N)"
         TRTSDT  = "Date of First Exposure to Treatment"
         TRTEDT  = "Date of Last Exposure to Treatment"
         EXPDAYS = "Days on Treatment"
         CUMDOSE = "Cumulative Dose"
         AVGDD   = "Average Daily Dose"
         RANDFL  = "Randomized Population Flag"
         SAFFL   = "Safety Population Flag"
         ITTFL   = "Intent-To-Treat Population Flag"
         PPROTFL = "Per-Protocol Population Flag"
         COMPFL  = "Completed Study Flag"
         EOSSTT  = "End of Study Status"
         DCSREAS = "Reason for Discontinuation from Study"
         DTHFL1  = "Death Flag"
         DTHDT   = "Date of Death"
         DTHADY  = "Relative Day of Death";

   keep STUDYID USUBJID SUBJID SITEID AGE AGEU AGEGR1 AGEGR1N
        SEX SEXGR1 SEXGR1N RACE RACEGR1 RACEGR1N ETHNIC COUNTRY
        TRT01P TRT01PN TRT01A TRT01AN TRTSDT TRTEDT TRTEMW1 TRTEMW2
        EXPDAYS CUMDOSE AVGDD MAXDOSE
        RANDFL SAFFL ITTFL PPROTFL COMPFL EOSSTT EOSDT DCSREAS DCTREAS
        MAJORDV NAE ANYSER DTHFL1 DTHDT DTHADY RFSTDT RFENDT BRTHDT;
run;

/* Population counts to the log, so a rerun that changes them is noticed
   before anyone regenerates the tables. */
%nobs(ds=adam.adsl, out=n_all);
%put NOTE: ADSL built with &n_all subjects.;
