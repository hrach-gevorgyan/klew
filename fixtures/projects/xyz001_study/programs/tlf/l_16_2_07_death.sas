/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : l_16_2_07_death.sas
  Purpose  : Listing 16.2.7 - Deaths and Serious Adverse Events
  Inputs   : ADAM.ADAE
  Output   : output/l_16_2_07_death.rtf
  Author   : Statistical Programming
  Created  : 2023-11-08
  ----------------------------------------------------------------------------
  Listings carry every record, so they are sorted by site and subject the way
  a reviewer reads them rather than by the analysis keys.
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adae, minobs=1);

proc sort data = adam.adae out = work.lst;
   by SITEID USUBJID;
run;

%std_titles(num=16.2.7, text1=Deaths and Serious Adverse Events, pop=All Randomised Subjects);
%std_foot(text=Records are listed in site and subject order.);

ods rtf file = "&root/output/l_16_2_07_death.rtf" style = journal;

proc report data = work.lst nowd split = "|";
   column SITEID USUBJID TRT01P;
   define SITEID  / order   "Site"    width = 8;
   define USUBJID / order   "Subject" width = 20;
   define TRT01P  / display "Treatment" width = 20;
run;

ods rtf close;
