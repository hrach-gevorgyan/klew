/* QC021 — the comparison runs and nothing reads the result. In an unattended
   run this finishes green whether the datasets matched or not. */
proc compare base=adam.adsl compare=qc.adsl listall;
run;

proc compare base=adam.adae compare=qc.adae listall;
run;
