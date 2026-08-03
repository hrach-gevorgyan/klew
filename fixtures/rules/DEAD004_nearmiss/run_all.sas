/*----------------------------------------------------------------------
  STATUS: not executed in SAS. The near-miss for DEAD004.

  Every program is in the driver, so nothing is reported. The driver
  itself must not be flagged either: nothing includes a driver, and a rule
  that reported every driver as unrun would fire on every study there is.
  ----------------------------------------------------------------------*/

%include "01_adam_adsl.sas";
%include "02_adam_adae.sas";
%include "03_tlf_summary.sas";
