/*----------------------------------------------------------------------
  Deliberately broken: %macro derive_flags is never closed with %mend, so
  every step below it is inside the macro body rather than open code.
  ----------------------------------------------------------------------*/

%macro derive_flags(inds=, outds=);

   data &outds;
      set &inds;
      length saffl $ 1;
      if rfstdtc ne " " then saffl = "Y";
      else saffl = "N";
   run;

%macro second_macro(ds=);

   proc sort data=&ds;
      by usubjid;
   run;

%mend second_macro;

%derive_flags(inds=sdtm.dm, outds=work.dm_flagged);
