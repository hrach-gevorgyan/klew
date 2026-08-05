/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_1_02_scrnfail.sas
  Purpose  : Table 14.1.2 - Screening Failures by Reason
  Inputs   : ADAM.ADSL, ADAM.ADSL
  Output   : output/t_14_1_02_scrnfail.rtf
  Author   : Statistical Programming
  Created  : 2023-10-02
  Shell    : TLF shells v3.0, page 14.1.2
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

%make_table(data=work.res, out=t_14_1_02_scrnfail, num=14.1.2,
            title1=Screening Failures by Reason, pop=All Screened Subjects,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
