/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : f_15_03_km.sas
  Purpose  : Figure 15.3 - Kaplan-Meier Plot of Time to Response
  Inputs   : ADAM.ADTTE
  Output   : output/f_15_03_km.png
  Author   : Statistical Programming
  Created  : 2023-11-12
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adtte, minobs=1);

%std_titles(num=15.3, text1=Kaplan-Meier Plot of Time to Response, pop=ITT Population);

ods graphics / reset width = 9in height = 6in imagename = "f_15_03_km" imagefmt = png;
ods listing gpath = "&root/output" image_dpi = 300;

proc sgplot data = adam.adtte;
   series x = AVISITN y = AVAL / group = TRT01P markers;
   xaxis label = "Visit" values = (1 14 28 56 84 168 252 364);
   yaxis label = "Kaplan-Meier Plot of Time to Response";
   keylegend / position = bottom across = 3;
run;

ods listing close;
