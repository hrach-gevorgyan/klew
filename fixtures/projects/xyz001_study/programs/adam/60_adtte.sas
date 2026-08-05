/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 60_adtte.sas
  Purpose  : Build ADTTE, the time-to-event analysis dataset for time to first response.
  Inputs   : ADAM.ADQS, ADAM.ADSL
  Output   : ADAM.ADTTE
  Author   : Statistical Programming
  Created  : 2023-09-11
  ----------------------------------------------------------------------------
  Response is a 30% reduction from baseline sustained at the next visit.
  A subject who never responds is censored at their last assessment, and CNSR
  is 1 for censored and 0 for an event — the ADaM convention, which is the
  opposite of what PROC LIFETEST wants and is converted at the analysis step.
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adqs, minobs=1);

proc sort data = adam.adqs out = work.resp
     (where = (PARAMCD = "SSSTOT" and not missing(AVAL) and not missing(BASE)));
   by USUBJID AVISITN;
run;

data work.first_resp;
   set work.resp;
   by USUBJID AVISITN;
   retain _prev_resp 0 _found 0;
   length _resp 8;

   if first.USUBJID then do;
      _prev_resp = 0;
      _found     = 0;
   end;

   if BASE > 0 then _resp = (100 * (BASE - AVAL) / BASE >= 30);
   else _resp = 0;

   /* Sustained: this visit and the one before it both meet the threshold. */
   if _found = 0 and _resp = 1 and _prev_resp = 1 then do;
      _found = 1;
      RESPDT = ADT;
      output;
   end;

   _prev_resp = _resp;
   keep USUBJID RESPDT;
run;

proc sql;
   create table work.last_assess as
   select USUBJID, max(ADT) as LASTDT format = is8601da.
   from adam.adqs
   where PARAMCD = "SSSTOT" and not missing(AVAL)
   group by USUBJID;
quit;

data adam.adtte;
   length PARAMCD $8 PARAM $60 EVNTDESC $60 CNSDTDSC $60 SRCDOM $8;

   merge adam.adsl (in = insl keep = USUBJID TRT01P TRT01PN TRTSDT ITTFL)
         work.first_resp
         work.last_assess;
   by USUBJID;
   if insl and ITTFL = "Y";

   PARAMCD = "TTRESP";
   PARAM   = "Time to First Sustained Response (days)";
   SRCDOM  = "ADQS";

   if not missing(RESPDT) then do;
      ADT      = RESPDT;
      CNSR     = 0;
      EVNTDESC = "Sustained 30% reduction from baseline";
      CNSDTDSC = "";
   end;
   else do;
      ADT      = LASTDT;
      CNSR     = 1;
      EVNTDESC = "";
      CNSDTDSC = "Last available assessment";
   end;

   if not missing(ADT) and not missing(TRTSDT) then AVAL = (ADT - TRTSDT) + 1;

   format ADT is8601da.;
   keep USUBJID TRT01P TRT01PN ITTFL PARAMCD PARAM AVAL ADT CNSR
        EVNTDESC CNSDTDSC SRCDOM;
run;
