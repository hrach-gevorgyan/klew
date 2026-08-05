/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_2_01_primary.sas
  Purpose  : Table 14.2.1 - Change from Baseline in Total Score at Week 24
  Inputs   : ADAM.ADQS, ADAM.ADSL
  Output   : output/t_14_2_01_primary.rtf
  Author   : Statistical Programming
  Created  : 2023-10-01
  Shell    : TLF shells v3.0, page 14.2.1
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adqs, minobs=1);

%big_n(data=adam.adsl, where=ITTFL="Y", trtn=TRT01PN);

proc sort data = adam.adqs
     out = work.src (where = (PARAMCD = "SSSTOT" and ANL01FL = "Y" and ITTFL = "Y"));
   by USUBJID AVISITN;
run;

/* Mixed model for repeated measures, per SAP section 7.1: change from
   baseline with treatment, visit, treatment-by-visit and baseline as fixed
   effects, and an unstructured covariance within subject. */
ods output LSMeans = work.lsm Diffs = work.diffs;

proc mixed data = work.src method = reml;
   class USUBJID TRT01PN AVISITN;
   model CHG = TRT01PN AVISITN TRT01PN * AVISITN BASE / ddfm = kr;
   repeated AVISITN / subject = USUBJID type = un;
   lsmeans TRT01PN * AVISITN / cl diff;
run;

data work.res;
   set work.lsm (where = (AVISITN = 168));
   length ROWLABEL $60 RESULT $16;
   ROWLABEL = "LS Mean (SE)";
   RESULT   = catx(" ", put(Estimate, 8.2), "(" || strip(put(StdErr, 8.3)) || ")");
   GRPORD   = 1;
run;

%make_table(data=work.res, out=t_14_2_01_primary, num=14.2.1,
            title1=Change from Baseline in Total Score at Week 24, pop=ITT Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
