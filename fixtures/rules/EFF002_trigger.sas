/* EFF002 — the same dataset read four times in one program. */
data work.a;
   set adam.adae;
run;
data work.b;
   set adam.adae;
run;
data work.c;
   set adam.adae;
run;
data work.d;
   set adam.adae;
run;
