%include "macros/mstd_setup.sas";

/* The whole SDTM build, driven from a spreadsheet-derived control table. Code
   like this is common and it defeats static analysis completely: the set of
   datasets produced depends on rows in CONTROL.DOMAIN_MAP. Klew must say so
   rather than report that this program touches nothing. */

proc printto log="&outpath.\build_log.txt" new;
run;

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

proc printto;
run;
