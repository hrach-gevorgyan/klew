/* modify and update change a dataset in place: the dataset is read AND
   written by the same step. A parser that maps `data X; modify X;` to a plain
   write reports a dataset that is written but never read, which is a false
   DEAD002 finding on completely normal code. */

data adam.adsl;
   modify adam.adsl;
   if saffl = "" then saffl = "N";
run;

data adam.adsl;
   modify adam.adsl work.adsl_updates;
   by usubjid;
run;

data work.master;
   update work.master_base work.master_trans;
   by usubjid;
run;

proc sql;
   update adam.adsl
      set trt01p = "Not Treated"
    where saffl = "N";
quit;
