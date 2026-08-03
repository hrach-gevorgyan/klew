/*---------------------------------------------------------------------------
  12_adam_advs.sas - vital signs analysis dataset (BDS).

  Produces : adam.advs
  Reads    : sdtm.vs, adam.adsl
  Spec     : ADaM-IG 1.3 (BDS), SAP section 6.4

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";
%include "macros/m_derive_shared.sas";

%assert_exists(ds=sdtm.vs);

/*---------------------------------------------------------------------------
  Parameters. PARAMCD drives everything downstream, so the mapping is written
  out rather than derived from the SDTM test code, which carries no units.
  ---------------------------------------------------------------------------*/

data work.vs_param;
   set sdtm.vs;
   length PARAM $60 PARAMCD $8 AVALU $20;

   PARAMCD = VSTESTCD;
   select (PARAMCD);
      when ("SYSBP") do;
         PARAM = "Systolic Blood Pressure (mmHg)";  PARAMN = 1; AVALU = "mmHg";
      end;
      when ("DIABP") do;
         PARAM = "Diastolic Blood Pressure (mmHg)"; PARAMN = 2; AVALU = "mmHg";
      end;
      when ("PULSE") do;
         PARAM = "Pulse Rate (beats/min)";          PARAMN = 3; AVALU = "beats/min";
      end;
      when ("TEMP") do;
         PARAM = "Temperature (C)";                 PARAMN = 4; AVALU = "C";
      end;
      when ("RESP") do;
         PARAM = "Respiratory Rate (breaths/min)";  PARAMN = 5; AVALU = "breaths/min";
      end;
      when ("WEIGHT") do;
         PARAM = "Weight (kg)";                     PARAMN = 6; AVALU = "kg";
      end;
      otherwise do;
         PARAM = VSTEST; PARAMN = 99; AVALU = VSSTRESU;
      end;
   end;

   AVAL = VSSTRESN;
   if missing(AVAL) then delete;
run;

/*---------------------------------------------------------------------------
  Treatment and reference dates.
  ---------------------------------------------------------------------------*/

%add_trt(data=work.vs_param, out=work.vs_trt);

data work.vs_dates;
   set work.vs_trt;
   %dtc2dt(dtc=VSDTC, out=ADT);
   format ADT date9.;
   %studyday(refdt=TRTSDT, dt=ADT, out=ADY);
run;

/*---------------------------------------------------------------------------
  Analysis visits. The protocol schedules assessments at day 1, 28, 56, 84
  and 168; the windows come from SAP appendix 2.
  ---------------------------------------------------------------------------*/

data work.vs_visits;
   set work.vs_dates;
   %visit_window(ady=ADY,
                 targets=1 28 56 84 168,
                 windows=-6 14 15 42 43 70 71 126 127 210,
                 avisitn=AVISITN, avisit=AVISIT);

   /* An unscheduled assessment keeps its own label rather than being forced
      into the nearest window, which would corrupt the by-visit means. */
   if missing(AVISITN) then do;
      AVISITN = 999;
      AVISIT  = "Unscheduled";
   end;
run;

/*---------------------------------------------------------------------------
  Baseline and change from baseline.
  ---------------------------------------------------------------------------*/

proc sort data=work.vs_visits out=work.vs_sorted;
   by USUBJID PARAMCD ADY ADT;
run;

data work.vs_baseflag;
   set work.vs_sorted;
   by USUBJID PARAMCD;
   length ABLFL $1;

   /* The last non-missing assessment on or before first dose is baseline.
      Reading forward and keeping the last qualifying record is what makes
      this work when a subject has several pre-dose assessments. */
   retain __lastpre .;
   if first.PARAMCD then __lastpre = .;
   if ADY <= 1 and not missing(AVAL) then __lastpre = ADY;
   drop __lastpre;

   ABLFL = "";
run;

proc sql;
   create table work.vs_base as
      select a.*, b.AVAL as BASE
        from work.vs_baseflag as a
        left join (select USUBJID, PARAMCD, AVAL
                     from work.vs_baseflag
                    where ADY <= 1) as b
          on a.USUBJID = b.USUBJID and a.PARAMCD = b.PARAMCD;
quit;

%derive_chg(data=work.vs_base, out=work.vs_chg);

/*---------------------------------------------------------------------------
  Clinically notable abnormalities, per protocol table 6.
  ---------------------------------------------------------------------------*/

data work.vs_crit;
   set work.vs_chg;
   length CRIT1 $80 CRIT1FL $1;

   select (PARAMCD);
      when ("SYSBP") do;
         CRIT1 = "Systolic BP >= 180 mmHg or increase >= 40 mmHg";
         if AVAL >= 180 or CHG >= 40 then CRIT1FL = "Y";
         else CRIT1FL = "N";
      end;
      when ("DIABP") do;
         CRIT1 = "Diastolic BP >= 110 mmHg or increase >= 30 mmHg";
         if AVAL >= 110 or CHG >= 30 then CRIT1FL = "Y";
         else CRIT1FL = "N";
      end;
      when ("PULSE") do;
         CRIT1 = "Pulse < 50 or > 120 beats/min";
         if AVAL < 50 or AVAL > 120 then CRIT1FL = "Y";
         else CRIT1FL = "N";
      end;
      when ("WEIGHT") do;
         CRIT1 = "Weight change >= 7% from baseline";
         if abs(PCHG) >= 7 then CRIT1FL = "Y";
         else CRIT1FL = "N";
      end;
      otherwise do;
         CRIT1 = ""; CRIT1FL = "";
      end;
   end;
run;

/*---------------------------------------------------------------------------
  Analysis flag: one record per subject, parameter and visit for the summary
  tables. Where a visit has several records the one closest to the target day
  wins, with the later record breaking a tie.
  ---------------------------------------------------------------------------*/

data work.vs_dist;
   set work.vs_crit;
   if AVISITN not in (., 999) then __dist = abs(ADY - AVISITN);
   else __dist = .;
run;

proc sort data=work.vs_dist;
   by USUBJID PARAMCD AVISITN __dist descending ADY;
run;

data work.advs_pre;
   set work.vs_dist;
   by USUBJID PARAMCD AVISITN;
   length ANL01FL $1;
   if first.AVISITN then ANL01FL = "Y";
   else ANL01FL = "";
   drop __dist;
run;

/*---------------------------------------------------------------------------
  Final ADVS.
  ---------------------------------------------------------------------------*/

proc sort data=work.advs_pre out=work.advs_sorted;
   by USUBJID PARAMN AVISITN ADT;
run;

data adam.advs;
   set work.advs_sorted;

   label PARAM   = "Parameter"
         PARAMCD = "Parameter Code"
         PARAMN  = "Parameter (N)"
         AVAL    = "Analysis Value"
         AVALU   = "Analysis Value Unit"
         BASE    = "Baseline Value"
         CHG     = "Change from Baseline"
         PCHG    = "Percent Change from Baseline"
         ADT     = "Analysis Date"
         ADY     = "Analysis Relative Day"
         AVISIT  = "Analysis Visit"
         AVISITN = "Analysis Visit (N)"
         ABLFL   = "Baseline Record Flag"
         ANL01FL = "Analysis Record Flag 01"
         CRIT1   = "Analysis Criterion 1"
         CRIT1FL = "Criterion 1 Evaluation Result Flag";

   keep STUDYID USUBJID TRT01P TRT01PN TRT01A TRT01AN SAFFL ITTFL
        PARAM PARAMCD PARAMN AVAL AVALU BASE CHG PCHG
        ADT ADY AVISIT AVISITN VISIT VISITNUM
        ABLFL ANL01FL CRIT1 CRIT1FL TRTSDT TRTEDT;
run;

%nobs(ds=adam.advs, out=n_vs);
%put NOTE: ADVS built with &n_vs records.;
