/* NEAR-MISS — the result is read and acted on. Checked at the end for both
   comparisons, which is the ordinary habit and must not fire. */
proc compare base=adam.adsl compare=qc.adsl listall;
run;

%if &sysinfo ne 0 %then %do;
   %put ERROR: ADSL does not match its QC version.;
%end;
