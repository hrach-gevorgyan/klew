/* Half the name is knowable. "Something ending in _ADSL, in ADAM" is far more
   useful to a reviewer than "unknown", and it is what PartiallyResolved is
   for. The suffix cases matter as much as the prefix ones. */

data adam.&prefix._adsl;
   set sdtm.dm;
run;

data work.adsl_&suffix;
   set adam.&prefix._adsl;
run;

data &lib..adae_&period._final;
   set adam.adae;
run;
