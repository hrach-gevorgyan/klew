/* NEAR-MISS — also a macro variable, but one Klew can resolve. A rule that
   fired here would flag every well-written macro-driven program in a study. */
%let source = sdtm.dm;

data work.out;
   set &source;
run;
