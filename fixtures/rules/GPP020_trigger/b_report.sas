/* And a reporting program quietly changes it. OPTIONS is global and sticky,
   so from here on every table prints a dot for a missing value — including
   the tables produced by programs that ran before this one, if the job is
   rerun in a different order. */
options missing='.';

proc print data=adam.adsl;
run;
