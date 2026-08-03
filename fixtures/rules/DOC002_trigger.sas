%macro derive_population_flags(inds=, outds=, popfl=);
   data &outds;
      set &inds;
      length &popfl $ 1 ittfl $ 1 agegr $ 10;

      if rfstdtc ne " " then &popfl = "Y";
      else &popfl = "N";

      if armcd in ("PBO", "DRUGX") then ittfl = "Y";
      else ittfl = "N";

      if age = . then agegr = "Missing";
      else if age < 65 then agegr = "<65";
      else agegr = ">=65";

      trtsdt = input(rfstdtc, yymmdd10.);
      format trtsdt date9.;
   run;
%mend derive_population_flags;
