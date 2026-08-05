/* The file the near-miss include resolves to. Its presence is the whole
   point of the fixture. */
%macro derive_flags(inds=);
   if not missing(aval) and aval > 0 then flagn = 1;
   else flagn = 0;
%mend derive_flags;
