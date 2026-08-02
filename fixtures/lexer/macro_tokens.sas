%let i      = 1;
%let ds1    = adsl;
%let lib    = adam;
%let prefix = adam;

data &prefix._adsl;
   set &lib..dm;
   indirect = "&&ds&i";
   dotted   = "&ds1.";
   bare     = "&ds1";
run;
