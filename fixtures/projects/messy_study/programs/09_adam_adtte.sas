%include "macros/mstd_setup.sas";

/* The analysis dataset name comes from a control table, so no static tool can
   say what this program writes. This is the TRACE001 case in a real shape. */

data _null_;
   set control.analysis_config;
   where analysis_id = "TTE";
   call symputx("ttelib", strip(target_library));
   call symputx("ttends", strip(target_dataset));
   call symputx("evtsrc", strip(source_dataset));
run;

data work.tte_events;
   set &evtsrc;
   where aeser = "Y";
run;

proc sql;
   create table work.first_event as
      select usubjid, min(astdt) as evtdt format=date9.
        from work.tte_events
       group by usubjid;
quit;

data &ttelib..&ttends;
   merge adam.adsl      (in=inadsl keep=usubjid trt01p trt01pn saffl trtsdt)
         work.first_event (in=inevt);
   by usubjid;
   if inadsl and saffl = "Y";

   if inevt then do;
      aval = evtdt - trtsdt;
      cnsr = 0;
   end;
   else do;
      aval = &maxfup - trtsdt;
      cnsr = 1;
   end;

   param   = "Time to First Serious AE";
   paramcd = "TTSAE";
run;
