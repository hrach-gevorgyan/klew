/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : l_16_2_05_compl.sas
  Purpose  : Listing 16.2.5 - Compliance and Drug Accountability
  Inputs   : ADAM.ADEX
  Output   : output/l_16_2_05_compl.rtf
  Author   : Statistical Programming
  Created  : 2023-11-06
  ----------------------------------------------------------------------------
  Listings carry every record, so they are sorted by site and subject the way
  a reviewer reads them rather than by the analysis keys.
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adex, minobs=1);

proc sort data = adam.adex out = work.lst;
   by SITEID USUBJID;
run;

%std_titles(num=16.2.5, text1=Compliance and Drug Accountability, pop=All Randomised Subjects);
%std_foot(text=Records are listed in site and subject order.);

ods rtf file = "&root/output/l_16_2_05_compl.rtf" style = journal;

proc report data = work.lst nowd split = "|";
   column SITEID USUBJID TRT01P;
   define SITEID  / order   "Site"    width = 8;
   define USUBJID / order   "Subject" width = 20;
   define TRT01P  / display "Treatment" width = 20;
run;

ods rtf close;
