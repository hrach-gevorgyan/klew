/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_1_04_medhist.sas
  Purpose  : Table 14.1.4 - Medical History by System Organ Class
  Inputs   : ADAM.ADMH, ADAM.ADSL
  Output   : output/t_14_1_04_medhist.rtf
  Author   : Statistical Programming
  Created  : 2023-10-04
  Shell    : TLF shells v3.0, page 14.1.4
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.admh, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sort data = adam.admh out = work.src (where = (TRTEMFL = "Y" and AOCCFL = "Y"));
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

%make_table(data=work.res, out=t_14_1_04_medhist, num=14.1.4,
            title1=Medical History by System Organ Class, pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
