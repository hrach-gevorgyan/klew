/* The classic SAS quoting hazard, and the reason its documentation tells you
   not to put semicolons or unmatched quotes in a comment statement.

   A `*` comment ends at the FIRST semicolon — quoting does not protect it. So
   the comment below ends inside the quoted text, and the apostrophe left
   stranded afterwards opens a string literal that runs on until the next
   apostrophe, swallowing real code on the way.

   Klew must reproduce this faithfully. Being "helpful" and treating the whole
   line as a comment would hide a genuine defect in the user's program. */

* a comment holding a quoted semicolon: 'a;b' ;

data work.swallowed;
   set sdtm.dm;
run;

* the next apostrophe closes the runaway string: ' ;

data work.back_to_normal;
   set sdtm.ae;
run;
