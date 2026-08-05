/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_12_vitals.sas
  Purpose  : Table 14.3.12 - Vital Signs by Visit
  Inputs   : ADAM.ADVS, ADAM.ADSL
  Output   : output/t_14_3_12_vitals.rtf
  Author   : Statistical Programming
  Created  : 2023-10-08
  Shell    : TLF shells v3.0, page 14.3.12
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.advs, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sort data = adam.advs out = work.src (where = (ANL01FL = "Y"));
   by TRT01PN AVISITN PARAMCD;
run;

proc means data = work.src noprint;
   by TRT01PN AVISITN PARAMCD;
   var AVAL CHG;
   output out = work.stats
          n = n_aval n_chg  mean = m_aval m_chg  std = s_aval s_chg
          median = md_aval md_chg  min = mn_aval mn_chg  max = mx_aval mx_chg;
run;

data work.res;
   set work.stats;
   length ROWLABEL $60 RESULT $16;
   ROWLABEL = "n";        RESULT = strip(put(n_aval, best.));            GRPORD = 1; output;
   ROWLABEL = "Mean (SD)"; RESULT = catx(" ", put(m_aval, 8.2),
                                     "(" || strip(put(s_aval, 8.3)) || ")"); GRPORD = 2; output;
   ROWLABEL = "Median";   RESULT = strip(put(md_aval, 8.2));             GRPORD = 3; output;
   ROWLABEL = "Min, Max"; RESULT = catx(", ", put(mn_aval, 8.1),
                                     put(mx_aval, 8.1));                 GRPORD = 4; output;
run;

%make_table(data=work.res, out=t_14_3_12_vitals, num=14.3.12,
            title1=Vital Signs by Visit, pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
