/* RISK005 — Klew's own coverage. The title string is never closed, so
   everything after it is swallowed and this program's facts are incomplete. */
data work.first;
   set sdtm.dm;
run;

title "Study ABC-001;

data work.never_seen;
   set sdtm.ae;
run;
