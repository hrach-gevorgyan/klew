/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_2_04_ttr.sas
  Purpose  : Table 14.2.4 - Time to First Sustained Response
  Inputs   : ADAM.ADTTE, ADAM.ADSL
  Output   : output/t_14_2_04_ttr.rtf
  Author   : Statistical Programming
  Created  : 2023-10-04
  Shell    : TLF shells v3.0, page 14.2.4
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adtte, minobs=1);

%big_n(data=adam.adsl, where=ITTFL="Y", trtn=TRT01PN);

proc sort data = adam.adtte out = work.src (where = (PARAMCD = "TTRESP" and ITTFL = "Y"));
   by TRT01PN;
run;

/* CNSR is 1 for censored in ADaM and PROC LIFETEST wants the event value,
   so the event indicator is passed explicitly rather than relying on the
   default. */
ods output Quartiles = work.quart HomTests = work.logrank;

proc lifetest data = work.src method = km conftype = loglog;
   time AVAL * CNSR(1);
   strata TRT01PN;
run;

data work.res;
   set work.quart (where = (Percent = 50));
   length ROWLABEL $60 RESULT $16;
   ROWLABEL = "Median time to response (days)";
   RESULT   = catx(" ", put(Estimate, 8.1),
                   "(" || strip(put(LowerLimit, 8.1)) || ", " ||
                   strip(put(UpperLimit, 8.1)) || ")");
   GRPORD   = 1;
run;

%make_table(data=work.res, out=t_14_2_04_ttr, num=14.2.4,
            title1=Time to First Sustained Response, pop=ITT Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
