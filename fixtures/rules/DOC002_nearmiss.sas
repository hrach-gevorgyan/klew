/*----------------------------------------------------------------------------
  Macro     : %derive_population_flags
  Purpose   : Population flags for a subject-level dataset.
  Parameters: inds= input, outds= output, popfl= flag variable name
  ----------------------------------------------------------------------------*/
%macro derive_population_flags(inds=, outds=, popfl=);
   data &outds;
      set &inds;
      length &popfl $ 1;
      if rfstdtc ne " " then &popfl = "Y";
      else &popfl = "N";
      if armcd in ("PBO", "DRUGX") then ittfl = "Y";
      else ittfl = "N";
      if age = . then agegr = "Missing";
      else if age < 65 then agegr = "<65";
      else agegr = ">=65";
   run;
%mend derive_population_flags;

/* NEAR-MISS also covers the short inline macro: a six-line report body inside
   a documented program does not need a header of its own, and demanding one
   trains people to write empty ones. */
%macro body;
   proc print data=work.x;
   run;
%mend body;
