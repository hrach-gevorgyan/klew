/* Produces t_14_1_1_demog.rtf — demographics. */
data work.table;
   set adam.adsl;
   keep usubjid trt01p age;
run;

ods rtf file="output/t_14_1_1_demog.rtf" style=journal;

proc print data=work.table noobs;
run;

ods rtf close;
