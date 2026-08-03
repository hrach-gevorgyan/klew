/* DEAD001 — defined, and nothing calls it by name. */
%macro superseded_flags(inds=, outds=);
   data &outds;
      set &inds;
      saffl = "Y";
   run;
%mend superseded_flags;
