/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_1_09_devi.sas
  Purpose  : Table 14.1.9 - Protocol Deviations
  Inputs   : ADAM.ADSL, ADAM.ADSL
  Output   : output/t_14_1_09_devi.rtf
  Author   : Statistical Programming
  Created  : 2023-10-09
  Shell    : TLF shells v3.0, page 14.1.9
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adsl, minobs=1);

%big_n(data=adam.adsl, where=ITTFL="Y", trtn=TRT01PN);

proc sql;
   create table work.counts as
   select TRT01PN, TRT01P, count(distinct USUBJID) as N
   from adam.adsl
   where SAFFL = "Y"
   group by TRT01PN, TRT01P;
quit;

data work.res;
   set work.counts;
   length ROWLABEL $60 RESULT $16;
   %pct(n=N, big_n=&bignt, out=RESULT);
   ROWLABEL = "Subjects with data";
   GRPORD = 1;
run;

%make_table(data=work.res, out=t_14_1_09_devi, num=14.1.9,
            title1=Protocol Deviations, pop=All Randomised Subjects,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
