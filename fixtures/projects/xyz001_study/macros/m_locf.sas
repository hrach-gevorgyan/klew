/*----------------------------------------------------------------------------
  Macro    : %locf
  Purpose  : Carry the last observed value forward across the analysis visits.
  Params   : data=  BDS dataset, one row per subject, parameter and visit
             out=   dataset to create
             by=    grouping within which to carry forward
  Example  : %locf(data=work.advs_all, out=work.advs_locf, by=USUBJID PARAMCD);
  ----------------------------------------------------------------------------
  Only observed rows are carried; a row that was already imputed is not
  carried again, which would let one value propagate to the end of the study.
  DTYPE marks every derived row, because a mean over LOCF values and a mean
  over observed values are different numbers and the table must say which.
  ----------------------------------------------------------------------------*/
%macro locf(data=, out=, by=USUBJID PARAMCD);

   proc sort data = &data out = _locf_in;
      by &by AVISITN;
   run;

   data &out;
      set _locf_in;
      by &by AVISITN;
      length DTYPE $8;
      retain _lastval .;

      if first.%scan(&by, -1) then _lastval = .;

      if not missing(AVAL) then do;
         _lastval = AVAL;
         DTYPE = "";
      end;
      else if not missing(_lastval) then do;
         AVAL  = _lastval;
         DTYPE = "LOCF";
      end;

      drop _lastval;
   run;

   proc datasets library = work nolist;
      delete _locf_in;
   quit;

%mend locf;
