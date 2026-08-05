/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 10_dm.sas
  Purpose  : Build the SDTM DM domain from the demography and randomisation extracts.
  Inputs   : RAW.DEMOG, RAW.RANDOM, RAW.DISPOSITION, RAW.EXPOSURE
  Output   : SDTM.DM
  Author   : Statistical Programming
  Created  : 2023-05-08
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  RFSTDTC is the first dose, not the randomisation date. A subject who is
  randomised and never dosed has a blank RFSTDTC and appears in ITT and not in
  SAF, which is exactly what the disposition table has to show.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.demog, minobs=1);
%assert_exists(data=raw.random, minobs=1);

/* First and last dose per subject, which DM needs for the reference period. */
proc sql;
   create table work.dose_period as
   select subjid,
          min(exstdtc) as first_dose length = 10,
          max(coalesce(exendtc, exstdtc)) as last_dose length = 10
   from raw.exposure
   where not missing(exstdtc)
   group by subjid;
quit;

proc sort data = raw.demog out = work.demog;
   by subjid;
run;

proc sort data = raw.random out = work.random;
   by subjid;
run;

proc sort data = work.dose_period;
   by subjid;
run;

data sdtm.dm;
   length STUDYID $8 DOMAIN $2 USUBJID $20 SUBJID $8 SITEID $4
          RFSTDTC RFENDTC RFXSTDTC RFXENDTC RFICDTC RFPENDTC $10
          DTHDTC $10 DTHFL $1 AGEU $6 SEX $1
          RACE $60 ETHNIC $30 ARMCD $8 ARM $40 ACTARMCD $8 ACTARM $40
          COUNTRY $3;

   merge work.demog (in = a)
         work.random (in = b)
         work.dose_period (in = c);
   by subjid;

   if a;

   STUDYID = "&studyid";
   DOMAIN  = "DM";
   SITEID  = put(input(siteno, 4.), z4.);
   SUBJID  = strip(subjid);
   USUBJID = catx("-", STUDYID, SITEID, SUBJID);

   RFICDTC  = icdtc;
   RFSTDTC  = first_dose;
   RFENDTC  = last_dose;
   RFXSTDTC = first_dose;
   RFXENDTC = last_dose;
   RFPENDTC = lastvisdtc;

   /* Death is recorded on the disposition CRF and again on the AE form. The
      disposition date is the one that goes in DM. */
   DTHDTC = deathdtc;
   if not missing(DTHDTC) then DTHFL = "Y";

   AGE  = input(agecrf, ?? 3.);
   AGEU = "YEARS";
   SEX  = upcase(sexcrf);

   RACE   = upcase(racecrf);
   ETHNIC = upcase(ethniccrf);

   /* Planned arm comes from the randomisation schedule; actual arm from what
      was dispensed. They differ for the subjects mis-randomised at site 0012. */
   ARMCD = upcase(plantrt);
   select (ARMCD);
      when ("PBO") ARM = "Placebo";
      when ("X10") ARM = "XYZ 10 mg";
      when ("X20") ARM = "XYZ 20 mg";
      otherwise    ARM = "";
   end;

   ACTARMCD = upcase(coalescec(acttrt, plantrt));
   select (ACTARMCD);
      when ("PBO") ACTARM = "Placebo";
      when ("X10") ACTARM = "XYZ 10 mg";
      when ("X20") ACTARM = "XYZ 20 mg";
      otherwise    ACTARM = "";
   end;

   COUNTRY = upcase(countrycd);

   keep STUDYID DOMAIN USUBJID SUBJID SITEID RFSTDTC RFENDTC RFXSTDTC RFXENDTC
        RFICDTC RFPENDTC DTHDTC DTHFL AGE AGEU SEX RACE ETHNIC
        ARMCD ARM ACTARMCD ACTARM COUNTRY;
run;

proc sort data = sdtm.dm;
   by USUBJID;
run;

%check_dup(data=sdtm.dm, by=USUBJID, out=work.dm_dups);
