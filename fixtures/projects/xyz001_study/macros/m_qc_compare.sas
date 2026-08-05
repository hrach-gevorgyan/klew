/*----------------------------------------------------------------------------
  Macro    : %qc_compare
  Purpose  : Compare a QC rebuild against production and keep the evidence.
  Params   : base=  the production dataset
             comp=  the QC rebuild
             out=   listing name, without extension
  Example  : %qc_compare(base=adam.adsl, comp=qc.adsl, out=qc_adsl);
  ----------------------------------------------------------------------------
  The .lst is the file SAS's LISTING destination writes. It is not a listing in
  the clinical sense — L 16.2.6 Adverse Events is a listing — and these go to
  qc/compare/ rather than to the deliverables folder for exactly that reason.

  No CRITERION, no METHOD, no ID, no KEEP or DROP. Every one of those lets a
  comparison pass while the two datasets differ, and a QC step that cannot
  fail is not a check. LISTALL is here so a failure names what differed —
  a comparison whose output says only "datasets differ" leaves nothing an
  auditor can read.
  ----------------------------------------------------------------------------*/
%macro qc_compare(base=, comp=, out=);

   ods listing file = "&root/qc/compare/&out..lst";

   proc compare base = &base compare = &comp listall;
   run;

   ods listing close;

   %if &sysinfo = 0 %then %do;
      %put NOTE: &base and &comp agree.;
   %end;
   %else %do;
      %put WARNING: &base and &comp differ, SYSINFO=&sysinfo. See &out..lst;
   %end;

%mend qc_compare;
