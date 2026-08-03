/* QC020 — a comparison that does not have to match. The criterion accepts
   differences up to 0.01, and without listall the log summarises rather than
   showing what differed. */
proc compare base=adam.adsl compare=qc.adsl criterion=0.01;
run;
