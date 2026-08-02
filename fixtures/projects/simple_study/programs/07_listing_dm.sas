/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 07_listing_dm.sas
  Purpose  : Subject listing for the safety population.
  Input    : ADAM.ADSL
  Output   : /data/study/output/l_subjects.rtf
  ----------------------------------------------------------------------*/

data work.dm_listing;
   set adam.adsl;
   where saffl = "Y";

   attrib usubjid label = "Subject Identifier"    length = $ 20
          trt01p  label = "Planned Treatment"     length = $ 40
          agegr1  label = "Age Group"             length = $ 10
          sex     label = "Sex"                   length = $ 1;

   keep usubjid siteid trt01p age agegr1 sex;
run;

proc sort data=work.dm_listing;
   by siteid usubjid;
run;

ods rtf file="/data/study/output/l_subjects.rtf" style=journal;

title1 "Study ABC-001";
title2 "Listing of Subjects in the Safety Population";
footnote1 "Generated from ADAM.ADSL";

proc print data=work.dm_listing noobs label;
   var usubjid siteid trt01p age agegr1 sex;
   format sex $sexf. agegr1 $agegr1f. trt01p $trtf.;
run;

ods rtf close;
title;
footnote;
