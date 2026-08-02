/*----------------------------------------------------------------------
  mstd_util.sas - small shared utilities.
  Includes mstd_setup.sas back, closing the cycle.
  ----------------------------------------------------------------------*/

%include "macros/mstd_setup.sas";

%macro chkobs(ds=);
   %local dsid nobs;
   %let dsid = %sysfunc(open(&ds));
   %if &dsid %then %do;
      %let nobs = %sysfunc(attrn(&dsid, nlobs));
      %let dsid = %sysfunc(close(&dsid));
      %put NOTE: &ds has &nobs observations.;
   %end;
   %else %put WARNING: &ds could not be opened.;
%mend chkobs;

%macro dtc2num(var=);
   input(&var, yymmdd10.)
%mend dtc2num;
