/* PROC APPEND writes to base= and reads data=, which is the reverse of the
   usual reading. Views are datasets that are also programs — reading the view
   reads its sources, but Klew should record the view as its own entity rather
   than inlining it. */

proc append base=adam.adae_all data=adam.adae force;
run;

proc append base=adam.adae_all data=archive.adae_2023;
run;

data work.vs_view / view=work.vs_view;
   set sdtm.vs;
   where vstestcd = "SYSBP";
run;

proc sql;
   create view work.lb_view as
      select usubjid, lbtestcd, lbstresn
        from sdtm.lb
       where lbcat = "CHEMISTRY";
quit;

proc means data=work.vs_view noprint;
   var vsstresn;
   output out=work.vs_stats mean=mean;
run;

data work.lb_from_view;
   set work.lb_view;
run;
