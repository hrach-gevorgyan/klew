/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : f_15_01_flow.sas
  Purpose  : Figure 15.1 - Subject Disposition Flow
  Inputs   : ADAM.ADSL
  Output   : output/f_15_01_flow.png
  Author   : Statistical Programming
  Created  : 2023-11-10
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adsl, minobs=1);

%std_titles(num=15.1, text1=Subject Disposition Flow, pop=ITT Population);

ods graphics / reset width = 9in height = 6in imagename = "f_15_01_flow" imagefmt = png;
ods listing gpath = "&root/output" image_dpi = 300;

proc sgplot data = adam.adsl;
   series x = AVISITN y = AVAL / group = TRT01P markers;
   xaxis label = "Visit" values = (1 14 28 56 84 168 252 364);
   yaxis label = "Subject Disposition Flow";
   keylegend / position = bottom across = 3;
run;

ods listing close;
