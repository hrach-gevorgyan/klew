/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : f_15_05_dili.sas
  Purpose  : Figure 15.5 - Peak ALT versus Peak Bilirubin
  Inputs   : ADAM.ADLB
  Output   : output/f_15_05_dili.png
  Author   : Statistical Programming
  Created  : 2023-11-14
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adlb, minobs=1);

%std_titles(num=15.5, text1=Peak ALT versus Peak Bilirubin, pop=ITT Population);

ods graphics / reset width = 9in height = 6in imagename = "f_15_05_dili" imagefmt = png;
ods listing gpath = "&root/output" image_dpi = 300;

proc sgplot data = adam.adlb;
   series x = AVISITN y = AVAL / group = TRT01P markers;
   xaxis label = "Visit" values = (1 14 28 56 84 168 252 364);
   yaxis label = "Peak ALT versus Peak Bilirubin";
   keylegend / position = bottom across = 3;
run;

ods listing close;
