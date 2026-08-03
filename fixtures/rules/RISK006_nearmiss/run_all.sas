/*----------------------------------------------------------------------
  STATUS: not executed in SAS. The near-miss for RISK006.

  Same two programs, same dependency, correct order. RISK006 must stay
  silent: firing here would mean flagging every well-ordered driver in
  every study, which is the fastest way to have the rule switched off.
  ----------------------------------------------------------------------*/

%include "01_adam_adsl.sas";
%include "02_adam_adae.sas";
