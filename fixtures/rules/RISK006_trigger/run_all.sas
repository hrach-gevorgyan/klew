/*----------------------------------------------------------------------
  STATUS: not executed in SAS. Written by hand to trigger RISK006.

  The driver runs the ADAE program BEFORE the ADSL program that creates
  the dataset ADAE reads. On a clean session ADAM.ADSL does not exist yet,
  so 02 either fails or — worse, if a previous run left a copy behind —
  silently uses stale data and the tables reconcile against nothing.

  The programs themselves are correct. Only the order here is wrong, which
  is exactly why this is invisible in review: nobody reads the driver.
  ----------------------------------------------------------------------*/

%include "02_adam_adae.sas";
%include "01_adam_adsl.sas";
