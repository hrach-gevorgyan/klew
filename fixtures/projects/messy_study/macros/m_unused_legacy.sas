/*----------------------------------------------------------------------
  m_unused_legacy.sas - superseded by m_derive_flags. Never called.

  Kept as the DEAD001 case: nothing in the project calls %legacy_flags.
  It is also the near-miss caveat — a macro can be called dynamically or
  from outside the project, so the finding must say "no call found here",
  not "this is dead".
  ----------------------------------------------------------------------*/

%macro legacy_flags(inds=, outds=);

   data &outds;
      set &inds;
      length saffl $ 1;
      if rfstdtc ne " " then saffl = "Y";
      else saffl = "N";
   run;

%mend legacy_flags;
