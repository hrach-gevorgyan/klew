/* NEAR-MISS — options set, none of them suppressing the log. NODATE and
   NONUMBER change page furniture, not evidence, and must not fire. */
options nodate nonumber ls=132 ps=60;

data adam.adsl;
   set sdtm.dm;
run;
