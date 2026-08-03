/*---------------------------------------------------------------------------
  m_derive_shared.sas — shared derivations.

  Includes m_lookup.sas for the reference ranges, and m_lookup.sas includes
  this file back for %sortu. Neither author noticed. RISK003 should find it.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "macros/m_lookup.sas";

%macro derive_chg(data=, out=, aval=AVAL, base=BASE);
   data &out;
      set &data;
      if nmiss(&aval, &base) = 0 then do;
         CHG = &aval - &base;
         if &base ne 0 then PCHG = 100 * CHG / &base;
         else PCHG = .;
      end;
   run;
%mend derive_chg;

%macro derive_baseline(data=, out=, by=USUBJID PARAMCD);
   proc sort data=&data out=__bl;
      by &by ADY;
   run;

   data &out;
      set __bl;
      by &by;
      retain BASE .;
      if first.PARAMCD then BASE = .;
      if ABLFL = "Y" then BASE = AVAL;
   run;
%mend derive_baseline;
