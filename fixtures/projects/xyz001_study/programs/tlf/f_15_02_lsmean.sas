/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : f_15_02_lsmean.sas
  Purpose  : Figure 15.2 - LS Mean Change from Baseline by Visit
  Inputs   : ADAM.ADQS
  Output   : output/f_15_02_lsmean.png
  Author   : Statistical Programming
  Created  : 2023-11-11
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adqs, minobs=1);

%std_titles(num=15.2, text1=LS Mean Change from Baseline by Visit, pop=ITT Population);

ods graphics / reset width = 9in height = 6in imagename = "f_15_02_lsmean" imagefmt = png;
ods listing gpath = "&root/output" image_dpi = 300;

proc sgplot data = adam.adqs;
   series x = AVISITN y = AVAL / group = TRT01P markers;
   xaxis label = "Visit" values = (1 14 28 56 84 168 252 364);
   yaxis label = "LS Mean Change from Baseline by Visit";
   keylegend / position = bottom across = 3;
run;

ods listing close;
