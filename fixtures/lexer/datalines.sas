data raw;
   infile datalines dsd;
   length subjid $ 12 note $ 40;
   input subjid $ note $;
   datalines;
ABC-001-0001,"a semicolon; inside"
ABC-001-0002,'an apostrophe inside'
ABC-001-0003,run; data not_a_step;
;
run;

data after;
   set raw;
run;
