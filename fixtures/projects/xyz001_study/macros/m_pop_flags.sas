/*----------------------------------------------------------------------------
  Macro    : %pop_flags
  Purpose  : Derive the analysis population flags defined in SAP section 4.
  Params   : none — reads and writes the variables named in the SAP
  Example  : %pop_flags();
  ----------------------------------------------------------------------------
  ITT is randomised, SAF is randomised and dosed, PP is SAF without a major
  deviation and with the week 24 assessment. Every population table in the
  study counts off these three flags, so they are derived once, in ADSL.
  ----------------------------------------------------------------------------*/
%macro pop_flags();

   length ITTFL SAFFL PPROTFL COMPLFL $1;

   /* Randomised. */
   if not missing(RANDDT) then ITTFL = "Y";
   else ITTFL = "N";

   /* Randomised and took at least one dose. */
   if ITTFL = "Y" and not missing(TRTSDT) then SAFFL = "Y";
   else SAFFL = "N";

   /* Per-protocol: dosed, no major deviation, week 24 assessment present. */
   if SAFFL = "Y" and MAJDEVFL ne "Y" and W24FL = "Y" then PPROTFL = "Y";
   else PPROTFL = "N";

   /* Completed the treatment period. */
   if SAFFL = "Y" and DCSREAS = "COMPLETED" then COMPLFL = "Y";
   else COMPLFL = "N";

%mend pop_flags;
