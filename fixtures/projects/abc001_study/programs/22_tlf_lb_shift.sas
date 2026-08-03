/*---------------------------------------------------------------------------
  22_tlf_lb_shift.sas - Table 14.3.5, laboratory shift from baseline.

  Produces : t_14_3_5_lbshift.rtf
  Reads    : adam.adlb, adam.adsl
  Spec     : SAP section 10.5, shell 14.3.5

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adlb);

%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

/* The shift table uses the worst post-baseline result per subject and
   parameter, which ADLB has already flagged. */
data work.shift_src;
   set adam.adlb;
   where SAFFL = "Y" and AWORSTFL = "Y"
     and not missing(BNRIND) and not missing(ANRIND);
run;

proc freq data=work.shift_src noprint;
   tables TRT01PN * PARAMN * PARAMCD * PARAM * BNRIND * ANRIND
        / out=work.shift_counts(drop=percent);
run;

/* Denominator for a shift cell is the number of subjects with that baseline
   category, not the treatment-group total. Using the group total is the
   classic error here and makes every percentage too small. */
proc sql;
   create table work.shift_denom as
      select TRT01PN, PARAMCD, BNRIND, count(distinct USUBJID) as ROWN
        from work.shift_src
       group by TRT01PN, PARAMCD, BNRIND;
quit;

proc sql;
   create table work.shift_pct as
      select a.*, b.ROWN
        from work.shift_counts as a
        left join work.shift_denom as b
          on  a.TRT01PN = b.TRT01PN
          and a.PARAMCD = b.PARAMCD
          and a.BNRIND  = b.BNRIND;
quit;

data work.shift_display;
   set work.shift_pct;
   length VALUE $24 BASECAT ANLCAT $12;
   BASECAT = propcase(BNRIND);
   ANLCAT  = propcase(ANRIND);
   %npct(n=COUNT, big=ROWN, out=VALUE);

   select (BNRIND);
      when ("LOW")    BASEORD = 1;
      when ("NORMAL") BASEORD = 2;
      when ("HIGH")   BASEORD = 3;
      otherwise       BASEORD = 4;
   end;
run;

proc sort data=work.shift_display;
   by PARAMN PARAM BASEORD BASECAT ANLCAT TRT01PN;
run;

proc transpose data=work.shift_display out=work.shift_wide(drop=_name_)
     prefix=COL;
   by PARAMN PARAM BASEORD BASECAT ANLCAT;
   id TRT01PN;
   var VALUE;
run;

data work.t_shift;
   set work.shift_wide;
   by PARAMN;
   length DISPLAY $80;
   if first.PARAMN then DISPLAY = PARAM;
   else DISPLAY = "";
   keep DISPLAY BASECAT ANLCAT COL1 COL2 COL3;
run;

%export_table(ds=work.t_shift,
              file=t_14_3_5_lbshift,
              title2=Table 14.3.5,
              title3=Shift from Baseline in Laboratory Parameters (Worst Post-Baseline),
              pop=Safety Population);

/* The statistician asked for the underlying counts as a transfer file so the
   shifts can be reconciled against the listings. */
%export_transfer(ds=work.shift_display, file=lb_shift_counts);
