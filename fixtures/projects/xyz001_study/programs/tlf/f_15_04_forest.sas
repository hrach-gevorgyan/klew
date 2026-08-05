/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : f_15_04_forest.sas
  Purpose  : Figure 15.4 - Forest Plot of Subgroup Analyses
  Inputs   : ADAM.ADQS
  Output   : output/f_15_04_forest.png
  Author   : Statistical Programming
  Created  : 2023-11-13
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adqs, minobs=1);

%std_titles(num=15.4, text1=Forest Plot of Subgroup Analyses, pop=ITT Population);

ods graphics / reset width = 9in height = 6in imagename = "f_15_04_forest" imagefmt = png;
ods listing gpath = "&root/output" image_dpi = 300;

proc sgplot data = adam.adqs;
   series x = AVISITN y = AVAL / group = TRT01P markers;
   xaxis label = "Visit" values = (1 14 28 56 84 168 252 364);
   yaxis label = "Forest Plot of Subgroup Analyses";
   keylegend / position = bottom across = 3;
run;

ods listing close;
