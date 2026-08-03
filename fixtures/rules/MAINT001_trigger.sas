/* MAINT001 — every caller has to get eleven things right. */
%macro build_table(inds=, outds=, by=, where=, class=, var=, stat=, format=,
                   title=, footnote=, style=);
   data &outds;
      set &inds;
   run;
%mend build_table;
