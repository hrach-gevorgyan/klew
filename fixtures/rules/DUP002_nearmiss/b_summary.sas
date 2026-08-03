proc sql;
   create table work.lb_summary as
   select USUBJID,
          PARAMCD,
          count(*)          as N,
          mean(AVAL)        as MEANVAL,
          std(AVAL)         as SDVAL,
          min(AVAL)         as MINVAL,
          max(AVAL)         as MAXVAL,
          median(AVAL)      as MEDVAL
     from adam.adlb
    where not missing(AVAL)
    group by USUBJID, PARAMCD
   having count(*) > 1
    order by USUBJID, PARAMCD;
quit;

proc means data=work.lb_summary noprint nway;
   class PARAMCD;
   var MEANVAL;
   output out=work.lb_overall mean=GRANDMEAN std=GRANDSD;
run;
