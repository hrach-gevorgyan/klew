/* TRACE002 — the study depends on code kept somewhere else, which is not
   versioned or reviewed with it and can change underneath it. */
%include "\fileserver\global\macros\corp_setup.sas";

data work.x;
   set sdtm.dm;
run;
