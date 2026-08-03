/* A macro invocation needs no terminating semicolon in SAS, and real code
   routinely omits one. `%stamp(label=start)` below ends at its closing
   parenthesis.

   If the parser waits for a `;` that never arrives, the statement never ends:
   %derive is not seen as a definition, its body is never walked, and both
   datasets it touches vanish from the lineage graph. The call to it is then
   reported as a macro that was never defined here.

   `%put` is the near miss. It is a macro *statement* and does run to its
   semicolon, so ending the statement after the word `%put` would read the
   next word as the start of a step. */

%macro stamp(label=);
   %put NOTE: &label;
%mend stamp;

%stamp(label=start)

%macro derive(inds=, outds=);
   data &outds;
      set &inds;
      derived = 1;
   run;
%mend derive;

%derive(inds=sdtm.ae, outds=work.ae_flagged)

data adam.adae;
   set work.ae_flagged;
run;
