/* Merge with in= flags, dataset options on both sides, and a rename to avoid
   a variable collision. Three inputs, one output. */

proc sort data=sdtm.lb out=work.lb_sorted;
   by usubjid lbtestcd lbdtc;
run;

data adam.adlb;
   merge work.lb_sorted            (in=inlb)
         adam.adsl                 (in=inadsl keep=usubjid trt01p trt01pn saffl)
         work.lb_ranges            (in=inrange rename=(low=lbstnrlo high=lbstnrhi));
   by usubjid;

   if inlb and inadsl;

   if not inrange then do;
      lbstnrlo = .;
      lbstnrhi = .;
   end;

   length lbnrind $ 10;
   if lbstresn = . then lbnrind = "";
   else if lbstresn < lbstnrlo then lbnrind = "LOW";
   else if lbstresn > lbstnrhi then lbnrind = "HIGH";
   else lbnrind = "NORMAL";
run;
