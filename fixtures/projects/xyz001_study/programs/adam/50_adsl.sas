/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 50_adsl.sas
  Purpose  : Build ADSL, the subject-level analysis dataset.
  Inputs   : SDTM.DM, SDTM.EX, SDTM.DS, SDTM.SV, SDTM.VS, SDTM.QS, SDTM.SUPPDS
  Output   : ADAM.ADSL
  Author   : Statistical Programming
  Created  : 2023-08-07
  ADaM IG  : 1.3
  ----------------------------------------------------------------------------
  Everything downstream reads ADSL for treatment, dates and population
  flags, so a variable derived twice is a variable that can disagree with
  itself. Baseline weight, height and BMI come from VS at the baseline visit
  and are frozen here rather than recomputed in each BDS dataset.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.dm, minobs=1);
%assert_exists(data=sdtm.ex, minobs=1);

/* Treatment period from EX rather than DM, because DM carries the reference
   period and the analysis wants actual first and last dose. */
proc sql;
   create table work.trt_dates as
   select USUBJID,
          min(input(EXSTDTC, ?? is8601da.)) as TRTSDT format = is8601da.,
          max(input(coalescec(EXENDTC, EXSTDTC), ?? is8601da.)) as TRTEDT format = is8601da.,
          sum(EXDOSE) as CUMDOSE
   from sdtm.ex
   where not missing(EXSTDTC)
   group by USUBJID;
quit;

/* Discontinuation reason from the supplemental qualifier. */
proc sql;
   create table work.disc as
   select USUBJID, QVAL as DCSREAS length = 40
   from sdtm.suppds
   where QNAM = "DCSREAS";
quit;

/* Baseline vitals: the last non-missing value on or before first dose. */
proc sql;
   create table work.vs_base as
   select a.USUBJID, a.VSTESTCD, a.VSSTRESN
   from sdtm.vs as a
   inner join work.trt_dates as b
     on a.USUBJID = b.USUBJID
   where input(a.VSDTC, ?? is8601da.) <= b.TRTSDT
   group by a.USUBJID, a.VSTESTCD
   having input(a.VSDTC, ?? is8601da.) = max(input(a.VSDTC, ?? is8601da.));
quit;

proc transpose data = work.vs_base out = work.vs_wide (drop = _name_)
               prefix = BL_;
   by USUBJID;
   id VSTESTCD;
   var VSSTRESN;
run;

/* Baseline efficacy score. */
proc sql;
   create table work.qs_base as
   select USUBJID, QSSTRESN as BASE_SSS
   from sdtm.qs
   where QSTESTCD = "SSSTOT" and VISITNUM = 1;
quit;

proc sort data = sdtm.dm out = work.dm;
   by USUBJID;
run;

data adam.adsl;
   length STUDYID $8 USUBJID $20 SUBJID $8 SITEID $4 COUNTRY $3
          TRT01P $20 TRT01A $20 ARM $40 ACTARM $40
          AGEGR1 $10 SEX $1 RACE $60 ETHNIC $30
          ITTFL SAFFL PPROTFL COMPLFL MAJDEVFL W24FL DTHFL $1
          DCSREAS $40 DCSREASP $40;

   merge work.dm      (in = indm)
         work.trt_dates (in = intrt)
         work.disc
         work.vs_wide
         work.qs_base;
   by USUBJID;
   if indm;

   /* Planned and actual treatment. TRT01P drives every summary column. */
   TRT01P  = put(ARMCD, $trtf.);
   TRT01A  = put(ACTARMCD, $trtf.);
   TRT01PN = input(put(ARMCD, $trtfn_i.), ?? best.);
   TRT01AN = input(put(ACTARMCD, $trtfn_i.), ?? best.);

   /* Age group per SAP section 4.2. */
   if not missing(AGE) then do;
      if AGE < 65 then AGEGR1N = 1;
      else if AGE < 75 then AGEGR1N = 2;
      else AGEGR1N = 3;
      AGEGR1 = put(AGEGR1N, agegr1f.);
   end;

   /* Baseline body measurements, frozen here. */
   WEIGHTBL = BL_WEIGHT;
   HEIGHTBL = BL_HEIGHT;
   if not missing(WEIGHTBL) and not missing(HEIGHTBL) and HEIGHTBL > 0
      then BMIBL = WEIGHTBL / ((HEIGHTBL / 100) ** 2);

   BASESSS = BASE_SSS;

   /* Randomisation and study day zero. */
   RANDDT = input(RFICDTC, ?? is8601da.);
   if not missing(TRTSDT) then TRTSDTM = TRTSDT;

   /* Treatment duration, inclusive of both endpoints. */
   if not missing(TRTSDT) and not missing(TRTEDT) then TRTDURD = (TRTEDT - TRTSDT) + 1;

   %pop_flags();

   format TRTSDT TRTEDT RANDDT is8601da.;

   keep STUDYID USUBJID SUBJID SITEID COUNTRY ARM ACTARM
        TRT01P TRT01PN TRT01A TRT01AN AGE AGEGR1 AGEGR1N SEX RACE ETHNIC
        WEIGHTBL HEIGHTBL BMIBL BASESSS RANDDT TRTSDT TRTEDT TRTDURD CUMDOSE
        ITTFL SAFFL PPROTFL COMPLFL DTHFL DCSREAS DCSREASP;
run;

proc sort data = adam.adsl;
   by USUBJID;
run;

%check_dup(data=adam.adsl, by=USUBJID, out=work.adsl_dups);
