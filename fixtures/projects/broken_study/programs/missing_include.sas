/*----------------------------------------------------------------------
  Deliberately broken: both includes point at files that do not exist.
  The second one is outside the project boundary entirely.
  ----------------------------------------------------------------------*/

%include "macros/does_not_exist.sas";
%include "/data/shared/global_macros/setup.sas";

data work.uses_missing_macro;
   set sdtm.dm;
run;

%missing_macro(inds=work.uses_missing_macro);
