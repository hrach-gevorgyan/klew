/* NEAR-MISS — exact match required and the log shows everything. This is what
   a validation looks like, and the rule must be silent on it. */
proc compare base=adam.adsl compare=qc.adsl listall;
run;

%put NOTE: compare returned &sysinfo;
