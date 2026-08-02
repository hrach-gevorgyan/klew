%include "macros/mstd_setup.sas";

/* Data arriving from outside SAS: an Excel workbook with spaces in the sheet
   and column names, and a delimited extract. Both are real project inputs and
   both are easy to lose entirely. */

libname xl xlsx "\\fileserver\studies\abc001\raw\site_enrollment.xlsx";
libname sdtm2 "/data/study/abc001/sdtm";   /* second libref, same path as SDTM */

data work.enrollment;
   set xl."Site Enrollment"n;
   rename 'Subject ID'n     = subjid
          'Site Number'n    = siteid
          'Enrollment Date'n = enrdt;
run;

libname xl clear;

proc import datafile="\\fileserver\studies\abc001\raw\deviations.csv"
            out=work.deviations
            dbms=csv
            replace;
   getnames=yes;
   guessingrows=max;
run;

data work.dev_flagged;
   merge work.deviations (in=indev)
         sdtm2.dm        (in=indm keep=usubjid subjid);
   by subjid;
   if indev;
run;
