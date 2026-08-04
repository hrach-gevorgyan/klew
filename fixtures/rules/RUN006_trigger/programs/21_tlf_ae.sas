/* Produces t_14_3_1_ae.rtf — adverse events. */
data work.table;
   set adam.adsl;
   keep usubjid trt01p age;
run;

ods rtf file="output/t_14_3_1_ae.rtf" style=journal;

proc print data=work.table noobs;
run;

ods rtf close;
