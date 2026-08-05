/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_1_11_country.sas
  Purpose  : Table 14.1.11 - Subject Disposition by Country
  Inputs   : ADAM.ADSL
  Output   : output/t_14_1_11_country.rtf
  Author   : Statistical Programming
  Created  : 2024-02-05
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adsl, minobs=1);

%big_n(data=adam.adsl, where=ITTFL="Y", trtn=TRT01PN);

proc sort data = adam.adsl out = work.src (where = (ITTFL = "Y"));
   by COUNTRY TRT01PN;
run;

data work.labelled;
   set work.src;
   length COUNTRYN $40;
   select (COUNTRY);
      when ("USA") COUNTRYN = "United States;
      when ("CAN") COUNTRYN = "Canada";
      when ("GBR") COUNTRYN = "United Kingdom";
      otherwise    COUNTRYN = "Other";
   end;
run;

proc freq data = work.labelled noprint;
   tables TRT01PN * COUNTRYN / out = work.f (drop = percent);
run;

%make_table(data=work.f, out=t_14_1_11_country, num=14.1.11,
            title1=Subject Disposition by Country, pop=ITT Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
