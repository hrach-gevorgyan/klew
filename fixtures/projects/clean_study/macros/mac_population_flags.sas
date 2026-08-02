/*----------------------------------------------------------------------------
  Macro     : %population_flags
  Purpose   : Derive the safety and ITT population flags for a subject-level
              dataset.
  Parameters:
    inds=   (required) input dataset, subject level, one row per USUBJID
    outds=  (required) output dataset
    trtvar= (optional) treatment variable, default TRT01P
  Requires  : INDS must contain RFSTDTC and the variable named by TRTVAR.
  Returns   : OUTDS = INDS plus SAFFL and ITTFL, same row count.
  Example   : %population_flags(inds=work.adsl_pre, outds=adam.adsl)
  ----------------------------------------------------------------------------*/

%macro population_flags(inds=, outds=, trtvar=trt01p);

   %if %length(&inds) = 0 or %length(&outds) = 0 %then %do;
      %put ERROR: %nrstr(%population_flags) requires inds= and outds=.;
      %return;
   %end;

   data &outds;
      set &inds;

      length saffl $ 1 ittfl $ 1;
      label saffl = "Safety Population Flag"
            ittfl = "Intent-to-Treat Population Flag";

      /* Safety: received at least one dose, evidenced by a first-dose date. */
      if not missing(rfstdtc) then saffl = "Y";
      else saffl = "N";

      /* ITT: randomised to a study arm, dosed or not. */
      if not missing(&trtvar) and &trtvar ne "Not Assigned" then ittfl = "Y";
      else ittfl = "N";
   run;

%mend population_flags;
