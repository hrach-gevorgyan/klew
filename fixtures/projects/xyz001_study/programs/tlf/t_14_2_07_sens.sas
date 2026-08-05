/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_2_07_sens.sas
  Purpose  : Table 14.2.7 - Primary Endpoint, Tipping Point Sensitivity Analysis
  Inputs   : ADAM.ADQS, ADAM.ADSL
  Output   : output/t_14_2_07_sens.rtf
  Author   : Statistical Programming
  Created  : 2024-01-22
  ----------------------------------------------------------------------------
  Added after the FDA information request of 2024-01-15 asking for a tipping
  point analysis of the missing week 24 assessments.
  ----------------------------------------------------------------------------*/

/* The delta-adjustment macro was written for this analysis and lives with
   the study rather than in the standards library. */
%include "macros/m_tipping_point.sas";

%assert_exists(data=adam.adqs, minobs=1);

%big_n(data=adam.adsl, where=ITTFL="Y", trtn=TRT01PN);

proc sort data = adam.adqs out = work.src
     (where = (PARAMCD = "SSSTOT" and AVISITN = 168 and ITTFL = "Y"));
   by USUBJID;
run;

%tipping_point(data=work.src, out=work.tipped, delta=0 1 2 3 4 5);

proc means data = work.tipped noprint;
   by TRT01PN DELTA;
   var CHG;
   output out = work.stats n = n mean = m std = s;
run;

data work.res;
   set work.stats;
   length ROWLABEL $60 RESULT $16;
   ROWLABEL = catx(" ", "Delta =", put(DELTA, 3.));
   RESULT   = catx(" ", put(m, 8.2), "(" || strip(put(s, 8.3)) || ")");
   GRPORD   = 1;
run;

%make_table(data=work.res, out=t_14_2_07_sens, num=14.2.7,
            title1=Primary Endpoint Tipping Point Sensitivity Analysis,
            pop=ITT Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
