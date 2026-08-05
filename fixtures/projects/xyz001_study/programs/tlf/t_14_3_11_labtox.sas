/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_11_labtox.sas
  Purpose  : Table 14.3.11 - Maximum Post-Baseline Toxicity Grade
  Inputs   : ADAM.ADLB, ADAM.ADSL
  Output   : output/t_14_3_11_labtox.rtf
  Author   : Statistical Programming
  Created  : 2023-10-07
  Shell    : TLF shells v3.0, page 14.3.11
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adlb, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sort data = adam.adlb out = work.src (where = (TRTEMFL = "Y" and AOCCFL = "Y"));
   by TRT01PN AEBODSYS AEDECOD;
run;

proc freq data = work.src noprint;
   tables TRT01PN * AEBODSYS * AEDECOD / out = work.f (drop = percent);
run;

data work.res;
   set work.f;
   length ROWLABEL $60 RESULT $16;
   select (TRT01PN);
      when (0) %pct(n=count, big_n=&bign0, out=RESULT);
      when (1) %pct(n=count, big_n=&bign1, out=RESULT);
      when (2) %pct(n=count, big_n=&bign2, out=RESULT);
      otherwise RESULT = "";
   end;
   ROWLABEL = catx(" - ", AEBODSYS, AEDECOD);
   GRPORD = 1;
run;

%make_table(data=work.res, out=t_14_3_11_labtox, num=14.3.11,
            title1=Maximum Post-Baseline Toxicity Grade, pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);

/* The toxicity grade labels come from the corporate CTCAE catalogue, which
   is versioned by the standards group and loaded by the site autoexec. */
data work.labelled;
   set work.res;
   format ROWLABEL $ctcaegr.;
run;
