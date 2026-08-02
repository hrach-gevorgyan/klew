/*----------------------------------------------------------------------
  Deliberately broken: the title string is never closed. Everything after
  it is swallowed by the open literal, including the following steps.
  ----------------------------------------------------------------------*/

data work.first;
   set sdtm.dm;
run;

title "Study ABC-001 Summary;

data work.never_parsed;
   set sdtm.ae;
run;

proc print data=work.never_parsed;
run;
