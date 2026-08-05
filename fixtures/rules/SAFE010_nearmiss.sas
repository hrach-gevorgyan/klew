/* NEAR-MISS — the same merge done properly, with BY and both sides sorted
   first. Ordinary code; the rule must be silent.

   The word `merge` also appears as a variable name below, which must not be
   read as a MERGE statement. */
proc sort data=sdtm.dm; by usubjid; run;
proc sort data=sdtm.ex; by usubjid; run;

data work.combined;
   merge sdtm.dm(in=a) sdtm.ex(in=b);
   by usubjid;
   if a and b;
   merge_note = "joined on usubjid";
run;

/* NEAR-MISS — a comma join carrying a WHERE is an inner join, and is how a
   great deal of correct SAS is written. */
proc sql;
   create table work.joined as
   select a.usubjid, b.aeterm
   from sdtm.dm as a, sdtm.ae as b
   where a.usubjid = b.usubjid;
quit;

/* NEAR-MISS — the same product, asked for on purpose. */
proc sql;
   create table work.grid as
   select * from work.visits cross join work.params;
quit;
