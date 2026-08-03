/* RISK003 — setup and util include each other, so execution order is
   undefined and neither can be reasoned about alone. */
%include "util.sas";
%let studyid = ABC-001;
