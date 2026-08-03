/*---------------------------------------------------------------------------
  01_sdtm_dm.sas — SDTM DM from raw demography and randomisation.

  Produces : sdtm.dm
  Reads    : raw.demog, raw.random, raw.exposure
  Spec     : SDTM-IG 3.4, study spec section 3.1

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=raw.demog);

proc sort data=raw.demog out=work.demog;
   by subjid;
run;

proc sort data=raw.random out=work.random;
   by subjid;
run;

/* First and last dose drive RFXSTDTC and RFXENDTC. */
proc sql;
   create table work.dosing as
      select subjid,
             min(exstdtc) as first_dose length=19,
             max(coalescec(exendtc, exstdtc)) as last_dose length=19
        from raw.exposure
       where exdose > 0
       group by subjid;
quit;

data sdtm.dm;
   merge work.demog   (in=a)
         work.random  (in=b)
         work.dosing  (in=c);
   by subjid;
   if a;

   length STUDYID $20 DOMAIN $2 USUBJID $40 SUBJID $10
          RFSTDTC RFENDTC RFXSTDTC RFXENDTC $19
          SITEID $10 SEX $1 RACE $60 ETHNIC $40
          ARM ACTARM $40 ARMCD ACTARMCD $8 COUNTRY $3;

   STUDYID = "&studyid";
   DOMAIN  = "DM";
   SUBJID  = put(subjid, z4.);
   USUBJID = catx("-", "&studyid", siteid, SUBJID);
   SITEID  = put(siteid, z3.);

   BRTHDTC = brthdtc;
   %dtc2dt(dtc=BRTHDTC, out=__brthdt);

   RFXSTDTC = first_dose;
   RFXENDTC = last_dose;
   RFSTDTC  = RFXSTDTC;
   RFENDTC  = RFXENDTC;

   %dtc2dt(dtc=RFSTDTC, out=__rfstdt);
   %age_at(brthdt=__brthdt, refdt=__rfstdt, out=AGE);
   AGEU = "YEARS";

   SEX     = upcase(sex);
   RACE    = upcase(race);
   ETHNIC  = upcase(ethnic);
   COUNTRY = upcase(country);

   /* Planned arm comes from randomisation; actual from what was dispensed. */
   if b then do;
      ARMCD = upcase(armcd);
      select (ARMCD);
         when ("PBO")  ARM = "&trt1";
         when ("A50")  ARM = "&trt2";
         when ("A100") ARM = "&trt3";
         otherwise     ARM = "";
      end;
   end;
   else do;
      ARMCD = "SCRNFAIL";
      ARM   = "Screen Failure";
   end;

   if c then do;
      ACTARMCD = ARMCD;
      ACTARM   = ARM;
   end;
   else do;
      ACTARMCD = "NOTTRT";
      ACTARM   = "Not Treated";
   end;

   DTHFL  = dthfl;
   DTHDTC = dthdtc;

   keep STUDYID DOMAIN USUBJID SUBJID SITEID RFSTDTC RFENDTC RFXSTDTC RFXENDTC
        BRTHDTC AGE AGEU SEX RACE ETHNIC ARM ARMCD ACTARM ACTARMCD COUNTRY
        DTHFL DTHDTC;
run;

proc sort data=sdtm.dm;
   by USUBJID;
run;
