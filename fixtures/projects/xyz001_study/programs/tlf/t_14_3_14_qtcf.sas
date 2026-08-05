/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_14_qtcf.sas
  Purpose  : Table 14.3.14 - QTcF Outliers
  Inputs   : ADAM.ADEG, ADAM.ADSL
  Output   : output/t_14_3_14_qtcf.rtf
  Author   : Statistical Programming
  Created  : 2023-10-01
  Shell    : TLF shells v3.0, page 14.3.14
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adeg, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sql;
   create table work.counts as
   select TRT01PN, TRT01P, count(distinct USUBJID) as N
   from adam.adeg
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

%make_table(data=work.res, out=t_14_3_14_qtcf, num=14.3.14,
            title1=QTcF Outliers, pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
