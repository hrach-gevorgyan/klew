/*----------------------------------------------------------------------
  STATUS: not executed in SAS. Written by hand to trigger DEAD004.

  The driver runs 01 and 03. 02_adam_adae.sas exists, looks finished, and
  nothing runs it. Either it was dropped from the run by accident — in
  which case a deliverable is quietly missing — or it is left over from an
  earlier version. Both are worth a minute before database lock.
  ----------------------------------------------------------------------*/

%include "01_adam_adsl.sas";
%include "03_tlf_summary.sas";
