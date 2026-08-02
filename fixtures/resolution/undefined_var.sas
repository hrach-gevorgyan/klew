/* The macro variable is never assigned anywhere in the project. Distinct from
   CallSymput: there is no assignment at all, which usually means a typo or a
   value passed in from an autoexec Klew cannot see. */

data work.out_&missing_prefix;
   set sdtm.dm;
run;

data work.typo;
   set &sdtm_lib..ae;
run;
