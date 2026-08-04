/* NEAR-MISS — options set, none of them suppressing the log. NODATE and
   NONUMBER change page furniture, not evidence, and must not fire. */
options nodate nonumber ls=132 ps=60;

data adam.adsl;
   set sdtm.dm;
run;

/* NEAR-MISS — `proc printto` with no `log=` restores the default destination
   rather than diverting it. This is how a program *ends* a redirect, and
   firing on it would flag the fix rather than the fault. */
proc printto;
run;
