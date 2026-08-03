/* TRACE004 — read, never produced here. This is the project's input boundary,
   which is usually legitimate and always worth stating in a lineage report. */
data work.subjects;
   set raw.demog;
run;
