/* NEAR-MISS — the format is applied and also defined right here, so nothing
   external is being relied on and the rule must stay quiet. */
proc format;
   value $racecd
      "1" = "White"
      "2" = "Black or African American";
run;

data work.listing;
   set sdtm.dm;
   format race $racecd.;
run;
