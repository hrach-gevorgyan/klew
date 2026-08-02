%let lib = raw;

data a;
   resolves    = "&lib";
   is_literal  = '&lib';
   mixed       = "prefix &lib suffix";
   apostrophe  = "it's fine";
   doubled     = 'it''s also fine';
run;
