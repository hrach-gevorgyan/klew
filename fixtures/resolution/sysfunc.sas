/* Computed by a function at macro-execution time. The value depends on when
   the program runs, so there is no static answer. */

%let stamp   = %sysfunc(putn(%sysfunc(today()), yymmddn8.));
%let envlib  = %sysget(STUDY_LIB);
%let cutoff  = %sysevalf(&stamp - 30);

data work.snapshot_&stamp;
   set adam.adsl;
run;

data &envlib..adsl_archive;
   set work.snapshot_&stamp;
run;
