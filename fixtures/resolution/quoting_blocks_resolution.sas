/* Quoting changes whether a reference is a reference at all. %nrstr(&lib)
   is the four characters "&lib", not a macro variable — treating it as one
   invents an edge. %unquote turns it back. */

%let lib = adam;

%let literal_text  = %nrstr(&lib..adsl);   /* text, not a reference */
%let real_ref      = &lib..adsl;           /* ADAM.ADSL */
%let unquoted      = %unquote(&literal_text);

data work.from_literal;
   set &literal_text;     /* resolves only because %let stored it unresolved */
run;

data work.from_real;
   set &real_ref;         /* ADAM.ADSL */
run;

%put NOTE: %nrstr(&lib) stays literal in the log;

data work.masked;
   set %nrstr(&lib..adsl);
run;
