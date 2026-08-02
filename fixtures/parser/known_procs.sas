/* The procs whose options Klew knows. Each names its inputs and outputs in a
   different place: data=/out=, out= on a statement, ods output, and a proc
   with two inputs (compare). */

proc sort data=sdtm.vs out=work.vs_sorted nodupkey;
   by usubjid vstestcd vsdtc;
run;

proc freq data=adam.adae noprint;
   tables trt01p * aedecod / out=work.ae_freq (drop=percent);
   where trtemfl = "Y";
run;

proc means data=adam.adlb noprint nway;
   class trt01p paramcd;
   var aval;
   output out=work.lb_stats (drop=_type_ _freq_)
          n=n mean=mean std=std min=min max=max;
run;

proc transpose data=work.lb_stats out=work.lb_wide (drop=_name_)
               prefix=stat_;
   by trt01p paramcd;
   var mean std;
run;

proc report data=work.ae_freq nowd;
   column trt01p aedecod count;
   define trt01p / group;
   define aedecod / group;
   define count / display;
run;

proc compare base=adam.adsl compare=qc.adsl
             out=work.adsl_diff outnoequal listall;
   id usubjid;
run;
