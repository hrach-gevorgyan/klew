/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 92_xpt.sas
  Purpose  : Write the SAS transport files for the submission package.
  Inputs   : ADAM.*, SDTM.*
  Output   : output/xpt/*.xpt
  Author   : Statistical Programming
  Created  : 2024-03-06
  ----------------------------------------------------------------------------
  Version 5 transport, one file per dataset, because that is what the agency
  gateway accepts. Names are truncated to eight characters and labels to
  forty, and anything longer is an error rather than a silent truncation.
  ----------------------------------------------------------------------------*/

%macro to_xpt(lib=, ds=);

   libname xptout xport "&root/output/xpt/&ds..xpt";

   proc copy in = &lib out = xptout memtype = data;
      select &ds;
   run;

   libname xptout clear;

%mend to_xpt;

%to_xpt(lib=adam, ds=adsl);
%to_xpt(lib=adam, ds=adae);
%to_xpt(lib=adam, ds=adlb);
%to_xpt(lib=adam, ds=advs);
%to_xpt(lib=adam, ds=adqs);
%to_xpt(lib=adam, ds=adtte);
%to_xpt(lib=sdtm, ds=dm);
%to_xpt(lib=sdtm, ds=ae);
%to_xpt(lib=sdtm, ds=lb);
%to_xpt(lib=sdtm, ds=vs);
%to_xpt(lib=sdtm, ds=ex);
%to_xpt(lib=sdtm, ds=ds);
