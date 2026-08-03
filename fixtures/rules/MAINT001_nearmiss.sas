/* NEAR-MISS — five parameters, comfortably under the threshold. A rule that
   fired here would flag most useful macros in a study. */
%macro build_table(inds=, outds=, by=, where=, title=);
   data &outds;
      set &inds;
   run;
%mend build_table;
