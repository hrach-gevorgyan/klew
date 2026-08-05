/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_01_aeover.sas
  Purpose  : Table 14.3.1 - Overview of Adverse Events
  Inputs   : ADAM.ADAE, ADAM.ADSL
  Output   : output/t_14_3_01_aeover.rtf
  Author   : Statistical Programming
  Created  : 2023-10-07
  Shell    : TLF shells v3.0, page 14.3.1
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adae, minobs=1);

%big_n(data=adam.adsl, where=SAFFL="Y", trtn=TRT01PN);

proc sql;
   create table work.counts as
   select TRT01PN, TRT01P, count(distinct USUBJID) as N
   from adam.adae
   where TRTEMFL = "Y"
   group by TRT01PN, TRT01P;
quit;

data work.res;
   set work.counts;
   length ROWLABEL $60 RESULT $16;
   %pct(n=N, big_n=&bignt, out=RESULT);
   ROWLABEL = "Subjects with data";
   GRPORD = 1;
run;

%make_table(data=work.res, out=t_14_3_01_aeover, num=14.3.1,
            title1=Overview of Adverse Events, pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
