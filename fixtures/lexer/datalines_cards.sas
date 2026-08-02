data raw;
   length subjid $ 12 site $ 6;
   input subjid $ site $;
   cards;
ABC-001-0001 SITE01
ABC-001-0002 SITE01
ABC-001-0003 SITE02
;
run;

data after;
   set raw;
run;
