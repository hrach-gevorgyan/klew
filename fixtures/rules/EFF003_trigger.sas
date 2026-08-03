/* EFF003 — every row is read, then most of them are thrown away. A where= on
   the set statement would read fewer. */
data work.severe;
   set adam.adae;
   if aesev = "SEVERE";
run;
