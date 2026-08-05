/*----------------------------------------------------------------------------
  Macro    : %assert_exists
  Purpose  : Stop the run if an expected input is missing or empty.
  Params   : data=  the dataset to check, libref.member
             minobs= the fewest rows that still make sense (default 1)
  Example  : %assert_exists(data=sdtm.dm, minobs=100);
  ----------------------------------------------------------------------------
  Called from the top of every derivation. A step that reads nothing produces
  an empty output and a clean log, and the first anybody hears of it is a
  table of zeros nobody can explain.
  ----------------------------------------------------------------------------*/
%macro assert_exists(data=, minobs=1);

   %local dsid nobs rc;

   %if %length(&data) = 0 %then %do;
      %put ERROR: %nrstr(%assert_exists) called with no DATA=.;
      %abort cancel;
   %end;

   %let dsid = %sysfunc(open(&data));
   %if &dsid = 0 %then %do;
      %put ERROR: &data does not exist.;
      %abort cancel;
   %end;

   %let nobs = %sysfunc(attrn(&dsid, nlobs));
   %let rc   = %sysfunc(close(&dsid));

   %if &nobs < &minobs %then %do;
      %put ERROR: &data has &nobs rows, fewer than the &minobs expected.;
      %abort cancel;
   %end;

   %put NOTE: &data has &nobs rows.;

%mend assert_exists;
