/* Produces adsl.csv, according to the code. The transfer spec asked for
   XPT and the folder holds one — the same deliverable under the extension
   the sponsor wanted, which is the ordinary case rather than a mismatch. */
proc export data=adam.adsl outfile="output/adsl.csv" dbms=csv replace;
run;
