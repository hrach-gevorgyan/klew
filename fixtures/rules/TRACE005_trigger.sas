/*---------------------------------------------------------------------------
  TRACE005 — the whole SDTM build, driven from a control table.

  Which domains get built depends on rows in CONTROL.DOMAIN_MAP, so the set of
  datasets this program writes does not exist in this file and cannot. Klew
  must say so: a report that stayed quiet would show this program touching
  nothing, which is the one thing that is definitely untrue.
  ---------------------------------------------------------------------------*/

data _null_;
   set control.domain_map;
   where active = "Y";
   call execute(cats('%build_one(domain=', domain,
                     ', src=', source_lib, '.', source_ds,
                     ', tgt=sdtm.', domain, ');'));
run;

%macro build_one(domain=, src=, tgt=);
   data &tgt;
      set &src;
      length domain $ 2;
      domain = upcase("&domain");
   run;
%mend build_one;
