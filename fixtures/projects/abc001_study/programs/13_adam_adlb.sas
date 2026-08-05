/*---------------------------------------------------------------------------
  13_adam_adlb.sas - laboratory analysis dataset (BDS).

  Produces : adam.adlb
  Reads    : sdtm.lb, adam.adsl, ref.lab_ranges, ref.ctcae_grades
  Spec     : ADaM-IG 1.3 (BDS), SAP sections 6.5 and 6.6

  This is the largest program in the study, and deliberately so. Lab analysis
  carries the most derivation of any domain: unit handling, reference ranges
  that vary by sex and age, CTCAE grading with per-parameter direction, shift
  categories, and the hepatotoxicity rules from protocol section 9. It should
  register as complex, because it is.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_lookup.sas";

%assert_exists(ds=sdtm.lb);
%assert_exists(ds=adam.adsl);

/*===========================================================================
  1. Parameters
  ===========================================================================*/

data work.lb_param;
   set sdtm.lb;
   length PARAM $80 PARAMCD $8 AVALU $20 PARCAT1 $40;

   PARAMCD = LBTESTCD;
   PARCAT1 = LBCAT;

   /* PARAMN drives table row order, which follows the SAP rather than the
      alphabetical order the lab supplies. */
   select (PARAMCD);
      when ("ALT")   do; PARAM = "Alanine Aminotransferase (U/L)";   PARAMN = 1;  end;
      when ("AST")   do; PARAM = "Aspartate Aminotransferase (U/L)"; PARAMN = 2;  end;
      when ("BILI")  do; PARAM = "Bilirubin (umol/L)";               PARAMN = 3;  end;
      when ("ALP")   do; PARAM = "Alkaline Phosphatase (U/L)";       PARAMN = 4;  end;
      when ("GGT")   do; PARAM = "Gamma Glutamyl Transferase (U/L)"; PARAMN = 5;  end;
      when ("ALB")   do; PARAM = "Albumin (g/L)";                    PARAMN = 6;  end;
      when ("CREAT") do; PARAM = "Creatinine (umol/L)";              PARAMN = 7;  end;
      when ("UREA")  do; PARAM = "Urea (mmol/L)";                    PARAMN = 8;  end;
      when ("K")     do; PARAM = "Potassium (mmol/L)";               PARAMN = 9;  end;
      when ("NA")    do; PARAM = "Sodium (mmol/L)";                  PARAMN = 10; end;
      when ("CA")    do; PARAM = "Calcium (mmol/L)";                 PARAMN = 11; end;
      when ("GLUC")  do; PARAM = "Glucose (mmol/L)";                 PARAMN = 12; end;
      when ("HGB")   do; PARAM = "Hemoglobin (g/L)";                 PARAMN = 20; end;
      when ("HCT")   do; PARAM = "Hematocrit (1)";                   PARAMN = 21; end;
      when ("RBC")   do; PARAM = "Erythrocytes (10^12/L)";           PARAMN = 22; end;
      when ("WBC")   do; PARAM = "Leukocytes (10^9/L)";              PARAMN = 23; end;
      when ("NEUT")  do; PARAM = "Neutrophils (10^9/L)";             PARAMN = 24; end;
      when ("LYM")   do; PARAM = "Lymphocytes (10^9/L)";             PARAMN = 25; end;
      when ("PLAT")  do; PARAM = "Platelets (10^9/L)";               PARAMN = 26; end;
      otherwise      do; PARAM = LBTEST;                             PARAMN = 99; end;
   end;

   AVAL  = LBSTRESN;
   AVALC = LBSTRESC;
   AVALU = LBSTRESU;

   /* A result reported as below the limit of quantitation carries no number.
      The convention in SAP 6.5 is half the limit, and the original text is
      kept so a reviewer can see what was substituted. */
   length DTYPE $20;
   if missing(AVAL) and index(LBORRES, "<") > 0 then do;
      AVAL  = input(compress(LBORRES, "<"), ?? best.) / 2;
      DTYPE = "LOQ";
   end;
   else if missing(AVAL) and index(LBORRES, ">") > 0 then do;
      AVAL  = input(compress(LBORRES, ">"), ?? best.);
      DTYPE = "LOQ";
   end;

   if missing(AVAL) then delete;
   /* Site 002 queried this subject's screening ALT the week before the
      February cut and the correction had not come back from the vendor,
      so it went in here to unblock the DSUR. Nobody took it out. */
   if usubjid = "ABC-002-011" and paramcd = "ALT" and avisitn = 1 then aval = 34;

run;

/*===========================================================================
  2. Treatment, dates and analysis visits
  ===========================================================================*/

%add_trt(data=work.lb_param, out=work.lb_trt);

data work.lb_dates;
   set work.lb_trt;
   %dtc2dt(dtc=LBDTC, out=ADT);
   format ADT date9.;
   %studyday(refdt=TRTSDT, dt=ADT, out=ADY);
run;

data work.lb_visits;
   set work.lb_dates;
   %visit_window(ady=ADY,
                 targets=1 28 56 84 168,
                 windows=-6 14 15 42 43 70 71 126 127 210,
                 avisitn=AVISITN, avisit=AVISIT);

   if missing(AVISITN) then do;
      AVISITN = 999;
      AVISIT  = "Unscheduled";
   end;
run;

/*===========================================================================
  3. Reference ranges

  Ranges vary by sex for the haematology parameters and by age for creatinine.
  The lookup carries both, and a parameter with no matching range keeps a
  missing indicator rather than a guessed one.
  ===========================================================================*/

proc sql;
   create table work.lb_ranges as
      select a.*,
             b.LOWER as ANRLO,
             b.UPPER as ANRHI,
             b.LOWER_ALERT as A1LO,
             b.UPPER_ALERT as A1HI
        from work.lb_visits as a
        left join ref.lab_ranges as b
          on  upcase(a.PARAMCD) = upcase(b.PARAMCD)
          and (b.SEX = "" or upcase(a.SEX) = upcase(b.SEX))
          and (b.AGE_LOW = . or a.AGE >= b.AGE_LOW)
          and (b.AGE_HIGH = . or a.AGE <= b.AGE_HIGH);
quit;

data work.lb_ind;
   set work.lb_ranges;
   length ANRIND $8 BNRIND $8;

   if      not missing(ANRLO) and AVAL < ANRLO then ANRIND = "LOW";
   else if not missing(ANRHI) and AVAL > ANRHI then ANRIND = "HIGH";
   else if nmiss(ANRLO, ANRHI) = 0             then ANRIND = "NORMAL";
   else ANRIND = "";

   /* Multiples of the upper limit, which the hepatotoxicity rules need. */
   if not missing(ANRHI) and ANRHI ne 0 then R2ANRHI = AVAL / ANRHI;
   else R2ANRHI = .;

   if not missing(ANRLO) and ANRLO ne 0 then R2ANRLO = AVAL / ANRLO;
   else R2ANRLO = .;
run;

/*===========================================================================
  4. Baseline

  Baseline is the last non-missing result on or before first dose. Subjects
  with no pre-dose result have no baseline, and every change-from-baseline
  statistic for them is missing rather than zero.
  ===========================================================================*/

proc sort data=work.lb_ind out=work.lb_sorted;
   by USUBJID PARAMCD ADY ADT;
run;

data work.lb_blflag;
   set work.lb_sorted;
   by USUBJID PARAMCD;
   length ABLFL $1;

   retain __blady .;
   if first.PARAMCD then __blady = .;
   if ADY <= 1 and not missing(AVAL) then __blady = ADY;

   ABLFL = "";
   drop __blady;
run;

proc sql;
   create table work.lb_lastpre as
      select USUBJID, PARAMCD, max(ADY) as __blady
        from work.lb_blflag
       where ADY <= 1 and not missing(AVAL)
       group by USUBJID, PARAMCD;
quit;

data work.lb_base_marked;
   merge work.lb_blflag (in=a)
         work.lb_lastpre;
   by USUBJID PARAMCD;
   if a;
   if ADY = __blady and not missing(__blady) then ABLFL = "Y";
   drop __blady;
run;

proc sql;
   create table work.lb_base as
      select a.*,
             b.AVAL   as BASE,
             b.ANRIND as BASENRIND
        from work.lb_base_marked as a
        left join (select USUBJID, PARAMCD, AVAL, ANRIND
                     from work.lb_base_marked
                    where ABLFL = "Y") as b
          on a.USUBJID = b.USUBJID and a.PARAMCD = b.PARAMCD;
quit;

data work.lb_chg;
   set work.lb_base;
   BNRIND = BASENRIND;

   if nmiss(AVAL, BASE) = 0 then do;
      CHG = AVAL - BASE;
      if BASE ne 0 then PCHG = 100 * CHG / BASE;
      else PCHG = .;
   end;

   /* Ratio to baseline is what the hepatotoxicity narrative uses, not the
      percentage change. */
   if nmiss(AVAL, BASE) = 0 and BASE ne 0 then R2BASE = AVAL / BASE;
   else R2BASE = .;

   drop BASENRIND;
run;

/*===========================================================================
  5. CTCAE grading

  Direction matters: for most parameters a high value is the toxicity, but
  for albumin, calcium, potassium, sodium, haemoglobin, neutrophils,
  lymphocytes and platelets a low value is. Grading the wrong direction
  produces a table that looks plausible and is wrong, which is why the
  direction is stated per parameter rather than inferred.
  ===========================================================================*/

data work.lb_grade;
   set work.lb_chg;
   length ATOXGRH ATOXGRL $2 ATOXDIR $8;

   ATOXGRH = "";
   ATOXGRL = "";
   ATOXDIR = "";

   select (PARAMCD);

      /*---- Hepatic: high is the toxicity, graded on multiples of ULN ----*/
      when ("ALT", "AST") do;
         ATOXDIR = "HIGH";
         if      R2ANRHI > 20                     then ATOXGRH = "4";
         else if 5   < R2ANRHI <= 20              then ATOXGRH = "3";
         else if 3   < R2ANRHI <= 5               then ATOXGRH = "2";
         else if 1   < R2ANRHI <= 3               then ATOXGRH = "1";
         else if not missing(R2ANRHI)             then ATOXGRH = "0";
      end;

      when ("BILI") do;
         ATOXDIR = "HIGH";
         if      R2ANRHI > 10                     then ATOXGRH = "4";
         else if 3   < R2ANRHI <= 10              then ATOXGRH = "3";
         else if 1.5 < R2ANRHI <= 3               then ATOXGRH = "2";
         else if 1   < R2ANRHI <= 1.5             then ATOXGRH = "1";
         else if not missing(R2ANRHI)             then ATOXGRH = "0";
      end;

      when ("ALP", "GGT") do;
         ATOXDIR = "HIGH";
         if      R2ANRHI > 20                     then ATOXGRH = "4";
         else if 5   < R2ANRHI <= 20              then ATOXGRH = "3";
         else if 2.5 < R2ANRHI <= 5               then ATOXGRH = "2";
         else if 1   < R2ANRHI <= 2.5             then ATOXGRH = "1";
         else if not missing(R2ANRHI)             then ATOXGRH = "0";
      end;

      /*---- Renal ----*/
      when ("CREAT") do;
         ATOXDIR = "HIGH";
         if      R2ANRHI > 6                      then ATOXGRH = "4";
         else if 3   < R2ANRHI <= 6               then ATOXGRH = "3";
         else if 1.5 < R2ANRHI <= 3               then ATOXGRH = "2";
         else if 1   < R2ANRHI <= 1.5             then ATOXGRH = "1";
         else if not missing(R2ANRHI)             then ATOXGRH = "0";
      end;

      /*---- Albumin: low is the toxicity, graded on absolute values ----*/
      when ("ALB") do;
         ATOXDIR = "LOW";
         if      . < AVAL < 20                    then ATOXGRL = "3";
         else if 20 <= AVAL < 30                  then ATOXGRL = "2";
         else if 30 <= AVAL < ANRLO               then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      /*---- Electrolytes: both directions are graded ----*/
      when ("K") do;
         ATOXDIR = "BOTH";
         if      AVAL > 7.0                       then ATOXGRH = "4";
         else if 6.0 < AVAL <= 7.0                then ATOXGRH = "3";
         else if 5.5 < AVAL <= 6.0                then ATOXGRH = "2";
         else if not missing(ANRHI) and ANRHI < AVAL <= 5.5 then ATOXGRH = "1";
         else if not missing(AVAL)                then ATOXGRH = "0";

         if      . < AVAL < 2.5                   then ATOXGRL = "4";
         else if 2.5 <= AVAL < 3.0                then ATOXGRL = "3";
         else if 3.0 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("NA") do;
         ATOXDIR = "BOTH";
         if      AVAL > 160                       then ATOXGRH = "4";
         else if 155 < AVAL <= 160                then ATOXGRH = "3";
         else if 150 < AVAL <= 155                then ATOXGRH = "2";
         else if not missing(ANRHI) and ANRHI < AVAL <= 150 then ATOXGRH = "1";
         else if not missing(AVAL)                then ATOXGRH = "0";

         if      . < AVAL < 120                   then ATOXGRL = "4";
         else if 120 <= AVAL < 130                then ATOXGRL = "3";
         else if 130 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("CA") do;
         ATOXDIR = "BOTH";
         if      AVAL > 3.4                       then ATOXGRH = "4";
         else if 3.1 < AVAL <= 3.4                then ATOXGRH = "3";
         else if 2.9 < AVAL <= 3.1                then ATOXGRH = "2";
         else if not missing(ANRHI) and ANRHI < AVAL <= 2.9 then ATOXGRH = "1";
         else if not missing(AVAL)                then ATOXGRH = "0";

         if      . < AVAL < 1.5                   then ATOXGRL = "4";
         else if 1.5 <= AVAL < 1.75               then ATOXGRL = "3";
         else if 1.75 <= AVAL < 2.0               then ATOXGRL = "2";
         else if 2.0 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("GLUC") do;
         ATOXDIR = "HIGH";
         if      AVAL > 27.8                      then ATOXGRH = "4";
         else if 13.9 < AVAL <= 27.8              then ATOXGRH = "3";
         else if 8.9  < AVAL <= 13.9              then ATOXGRH = "2";
         else if not missing(ANRHI) and ANRHI < AVAL <= 8.9 then ATOXGRH = "1";
         else if not missing(AVAL)                then ATOXGRH = "0";
      end;

      /*---- Haematology: low is the toxicity throughout ----*/
      when ("HGB") do;
         ATOXDIR = "LOW";
         if      . < AVAL < 65                    then ATOXGRL = "4";
         else if 65 <= AVAL < 80                  then ATOXGRL = "3";
         else if 80 <= AVAL < 100                 then ATOXGRL = "2";
         else if 100 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("WBC") do;
         ATOXDIR = "LOW";
         if      . < AVAL < 1.0                   then ATOXGRL = "4";
         else if 1.0 <= AVAL < 2.0                then ATOXGRL = "3";
         else if 2.0 <= AVAL < 3.0                then ATOXGRL = "2";
         else if 3.0 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("NEUT") do;
         ATOXDIR = "LOW";
         if      . < AVAL < 0.5                   then ATOXGRL = "4";
         else if 0.5 <= AVAL < 1.0                then ATOXGRL = "3";
         else if 1.0 <= AVAL < 1.5                then ATOXGRL = "2";
         else if 1.5 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("LYM") do;
         ATOXDIR = "LOW";
         if      . < AVAL < 0.2                   then ATOXGRL = "4";
         else if 0.2 <= AVAL < 0.5                then ATOXGRL = "3";
         else if 0.5 <= AVAL < 0.8                then ATOXGRL = "2";
         else if 0.8 <= AVAL < ANRLO              then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      when ("PLAT") do;
         ATOXDIR = "LOW";
         if      . < AVAL < 25                    then ATOXGRL = "4";
         else if 25 <= AVAL < 50                  then ATOXGRL = "3";
         else if 50 <= AVAL < 75                  then ATOXGRL = "2";
         else if 75 <= AVAL < ANRLO               then ATOXGRL = "1";
         else if not missing(AVAL)                then ATOXGRL = "0";
      end;

      otherwise do;
         ATOXDIR = "";
      end;

   end;

   /* One grade per record for the worst-grade tables, signed so that a low
      toxicity sorts away from a high one. */
   length ATOXGR $2;
   if not missing(ATOXGRH) and not missing(ATOXGRL) then do;
      if input(ATOXGRH, 8.) >= input(ATOXGRL, 8.) then ATOXGR = ATOXGRH;
      else ATOXGR = cats("-", ATOXGRL);
   end;
   else if not missing(ATOXGRH) then ATOXGR = ATOXGRH;
   else if not missing(ATOXGRL) then ATOXGR = cats("-", ATOXGRL);
run;

/*===========================================================================
  6. Baseline grade

  The shift-from-baseline-grade tables need the grade at baseline on every
  record, not only on the baseline record.
  ===========================================================================*/

proc sql;
   create table work.lb_bgrade as
      select a.*, b.ATOXGR as BTOXGR
        from work.lb_grade as a
        left join (select USUBJID, PARAMCD, ATOXGR
                     from work.lb_grade
                    where ABLFL = "Y") as b
          on a.USUBJID = b.USUBJID and a.PARAMCD = b.PARAMCD;
quit;

data work.lb_shift;
   set work.lb_bgrade;
   length SHIFT1 $20;

   /* Normal-range shift, which is what the shift tables display. */
   if nmiss(0, 0) = 0 and not missing(BNRIND) and not missing(ANRIND) then
      SHIFT1 = catx(" to ", propcase(BNRIND), propcase(ANRIND));
   else SHIFT1 = "";

   /* Grade worsening relative to baseline. */
   length GRDWORS $1;
   if not missing(ATOXGR) and not missing(BTOXGR) then do;
      if abs(input(ATOXGR, ?? 8.)) > abs(input(BTOXGR, ?? 8.)) then GRDWORS = "Y";
      else GRDWORS = "N";
   end;
run;

/*===========================================================================
  7. Hepatotoxicity, protocol section 9

  Hy's law needs ALT, AST and bilirubin evaluated together on the same
  subject, which means transposing to one row per subject and visit. This is
  the part of the program most likely to be wrong and least likely to be
  noticed, because the counts are small.
  ===========================================================================*/

proc sql;
   create table work.hep_wide as
      select USUBJID, AVISITN, AVISIT, ADT, TRT01P, TRT01PN,
             max(case when PARAMCD = "ALT"  then R2ANRHI end) as ALT_ULN,
             max(case when PARAMCD = "AST"  then R2ANRHI end) as AST_ULN,
             max(case when PARAMCD = "BILI" then R2ANRHI end) as BILI_ULN,
             max(case when PARAMCD = "ALP"  then R2ANRHI end) as ALP_ULN
        from work.lb_shift
       group by USUBJID, AVISITN, AVISIT, ADT, TRT01P, TRT01PN;
quit;

data work.hep_flags;
   set work.hep_wide;
   length HYSLAW ALTFL3 ALTFL5 ALTFL10 BILIFL2 $1;

   ALTFL3  = ifc(max(ALT_ULN, AST_ULN) >= 3,  "Y", "N");
   ALTFL5  = ifc(max(ALT_ULN, AST_ULN) >= 5,  "Y", "N");
   ALTFL10 = ifc(max(ALT_ULN, AST_ULN) >= 10, "Y", "N");
   BILIFL2 = ifc(BILI_ULN >= 2, "Y", "N");

   /* Hy's law: transaminase >= 3x ULN with bilirubin >= 2x ULN and no
      alternative cholestatic explanation, which ALP < 2x ULN stands in for. */
   if ALTFL3 = "Y" and BILIFL2 = "Y" and (ALP_ULN < 2 or missing(ALP_ULN))
      then HYSLAW = "Y";
   else HYSLAW = "N";
run;

proc sql;
   create table work.lb_hep as
      select a.*, b.HYSLAW, b.ALTFL3, b.ALTFL5, b.ALTFL10, b.BILIFL2
        from work.lb_shift as a
        left join work.hep_flags as b
          on  a.USUBJID = b.USUBJID
          and a.AVISITN = b.AVISITN;
quit;

/*===========================================================================
  8. Analysis flags
  ===========================================================================*/

data work.lb_dist;
   set work.lb_hep;
   if AVISITN not in (., 999) then __dist = abs(ADY - AVISITN);
   else __dist = .;
run;

proc sort data=work.lb_dist;
   by USUBJID PARAMCD AVISITN __dist descending ADY;
run;

data work.lb_anl;
   set work.lb_dist;
   by USUBJID PARAMCD AVISITN;
   length ANL01FL $1;
   if first.AVISITN then ANL01FL = "Y";
   else ANL01FL = "";
   drop __dist;
run;

/* Worst post-baseline grade per subject and parameter, which the worst-grade
   summary counts one row per subject from. */
proc sort data=work.lb_anl out=work.lb_worst;
   by USUBJID PARAMCD descending ATOXGR;
   where ADY > 1;
run;

data work.lb_worstflag;
   set work.lb_worst;
   by USUBJID PARAMCD;
   length AWORSTFL $1;
   if first.PARAMCD then AWORSTFL = "Y";
   else AWORSTFL = "";
   keep USUBJID PARAMCD AVISITN ADT AWORSTFL;
run;

proc sort data=work.lb_worstflag;
   by USUBJID PARAMCD AVISITN ADT;
run;

proc sort data=work.lb_anl;
   by USUBJID PARAMCD AVISITN ADT;
run;

data work.adlb_pre;
   merge work.lb_anl (in=a)
         work.lb_worstflag;
   by USUBJID PARAMCD AVISITN ADT;
   if a;
   if missing(AWORSTFL) then AWORSTFL = "";
run;

/*===========================================================================
  9. Final ADLB
  ===========================================================================*/

proc sort data=work.adlb_pre out=work.adlb_sorted;
   by USUBJID PARAMN AVISITN ADT;
run;

data adam.adlb;
   set work.adlb_sorted;

   label PARAM    = "Parameter"
         PARAMCD  = "Parameter Code"
         PARAMN   = "Parameter (N)"
         PARCAT1  = "Parameter Category 1"
         AVAL     = "Analysis Value"
         AVALU    = "Analysis Value Unit"
         BASE     = "Baseline Value"
         CHG      = "Change from Baseline"
         PCHG     = "Percent Change from Baseline"
         R2BASE   = "Ratio to Baseline"
         R2ANRHI  = "Ratio to Upper Limit of Normal"
         R2ANRLO  = "Ratio to Lower Limit of Normal"
         ANRLO    = "Analysis Normal Range Lower Limit"
         ANRHI    = "Analysis Normal Range Upper Limit"
         ANRIND   = "Analysis Reference Range Indicator"
         BNRIND   = "Baseline Reference Range Indicator"
         SHIFT1   = "Shift from Baseline (Normal Range)"
         ATOXGR   = "Analysis Toxicity Grade"
         ATOXGRH  = "Analysis Toxicity Grade High"
         ATOXGRL  = "Analysis Toxicity Grade Low"
         ATOXDIR  = "Toxicity Grade Direction"
         BTOXGR   = "Baseline Toxicity Grade"
         GRDWORS  = "Grade Worsened from Baseline"
         HYSLAW   = "Meets Hy's Law Criteria"
         ADT      = "Analysis Date"
         ADY      = "Analysis Relative Day"
         AVISIT   = "Analysis Visit"
         AVISITN  = "Analysis Visit (N)"
         ABLFL    = "Baseline Record Flag"
         ANL01FL  = "Analysis Record Flag 01"
         AWORSTFL = "Worst Post-Baseline Record Flag"
         DTYPE    = "Derivation Type";

   keep STUDYID USUBJID TRT01P TRT01PN TRT01A TRT01AN SAFFL ITTFL
        AGE SEX PARAM PARAMCD PARAMN PARCAT1
        AVAL AVALC AVALU BASE CHG PCHG R2BASE R2ANRHI R2ANRLO
        ANRLO ANRHI ANRIND BNRIND SHIFT1
        ATOXGR ATOXGRH ATOXGRL ATOXDIR BTOXGR GRDWORS
        HYSLAW ALTFL3 ALTFL5 ALTFL10 BILIFL2
        ADT ADY AVISIT AVISITN VISIT VISITNUM
        ABLFL ANL01FL AWORSTFL DTYPE TRTSDT TRTEDT;
run;

%nobs(ds=adam.adlb, out=n_lb);
%put NOTE: ADLB built with &n_lb records.;

/* Hy's law cases go to the log as well as the dataset: they are reportable
   events and nobody should have to open the data to find out there are any. */
proc sql noprint;
   select count(distinct USUBJID) into :n_hys trimmed
     from adam.adlb
    where HYSLAW = "Y";
quit;

%put NOTE: &n_hys subject(s) meet Hy%str(%')s law criteria.;
