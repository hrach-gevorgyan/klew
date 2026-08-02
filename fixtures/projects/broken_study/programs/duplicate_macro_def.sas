/*----------------------------------------------------------------------
  The same macro defined twice in one file with different bodies. SAS keeps
  the last definition; a symbol table that keeps the first points every call
  at code that never runs.
  ----------------------------------------------------------------------*/

%macro flag(inds=, outds=);
   data &outds;
      set &inds;
      saffl = "Y";
   run;
%mend flag;

%macro flag(inds=, outds=);
   data &outds;
      set &inds;
      if rfstdtc ne " " then saffl = "Y";
      else saffl = "N";
   run;
%mend flag;

%flag(inds=sdtm.dm, outds=work.dm_flagged);
