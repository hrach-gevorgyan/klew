/* The same macro variable holds different values at different points in the
   file. Position matters: a symbol table that keeps only the last value points
   both edges at RAW, which is a wrong graph rather than an uncertain one. */

%let lib = sdtm;

data &lib..first;      /* SDTM.FIRST */
   set raw.demog;
run;

%let lib = adam;

data &lib..second;     /* ADAM.SECOND */
   set &lib..first;    /* ADAM.FIRST — does not exist; the graph should show
                          it as read-but-never-written, which is the point */
run;
