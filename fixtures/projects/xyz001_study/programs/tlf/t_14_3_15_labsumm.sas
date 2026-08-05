/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_15_labsumm.sas
  Purpose  : Table 14.3.15 - Laboratory Results and Toxicity Grades by Visit
  Inputs   : ADAM.ADLB
  Output   : output/t_14_3_15_labsumm.rtf
  Author   : Statistical Programming
  Created  : 2024-02-19
  ----------------------------------------------------------------------------
  The shell puts the descriptive statistics and the toxicity grade counts side
  by side for each parameter, so the two summaries are built separately and
  combined on the parameter and visit keys.
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adlb, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sort data = adam.adlb out = work.src (where = (SAFFL = "Y"));
   by TRT01PN PARAMCD AVISITN;
run;

proc means data = work.src noprint;
   by TRT01PN PARAMCD AVISITN;
   var AVAL CHG;
   output out = work.desc n = n_aval mean = m_aval std = s_aval;
run;

proc freq data = work.src (where = (ATOXGRH >= 3)) noprint;
   tables TRT01PN * PARAMCD * AVISITN / out = work.tox (drop = percent);
run;

proc sort data = work.desc;
   by TRT01PN PARAMCD AVISITN;
run;

proc sort data = work.tox;
   by TRT01PN PARAMCD AVISITN;
run;

data work.combined;
   merge work.desc work.tox;
   by TRT01PN PARAMCD AVISITN;

   length ROWLABEL $60 RESULT $16;
   ROWLABEL = catx(" - ", PARAMCD, put(AVISITN, avisitnf.));
   RESULT   = catx(" ", put(m_aval, 8.2),
                   "(" || strip(put(s_aval, 8.3)) || ")",
                   "G3+:" || strip(put(count, 4.)));
   GRPORD = 1;
run;

%make_table(data=work.combined, out=t_14_3_15_labsumm, num=14.3.15,
            title1=Laboratory Results and Toxicity Grades by Visit,
            pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
