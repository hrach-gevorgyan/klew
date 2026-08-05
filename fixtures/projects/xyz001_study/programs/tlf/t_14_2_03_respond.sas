/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_2_03_respond.sas
  Purpose  : Table 14.2.3 - Responder Analysis at Week 24
  Inputs   : ADAM.ADQS, ADAM.ADSL
  Output   : output/t_14_2_03_respond.rtf
  Author   : Statistical Programming
  Created  : 2023-10-03
  Shell    : TLF shells v3.0, page 14.2.3
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adqs, minobs=1);

%big_n(data=adam.adsl, where=ITTFL="Y", trtn=TRT01PN);

proc sql;
   create table work.counts as
   select TRT01PN, TRT01P, count(distinct USUBJID) as N
   from adam.adqs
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

%make_table(data=work.res, out=t_14_2_03_respond, num=14.2.3,
            title1=Responder Analysis at Week 24, pop=ITT Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
