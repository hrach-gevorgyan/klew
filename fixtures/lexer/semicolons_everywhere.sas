/* Semicolons in every place they do not terminate a statement, plus empty
   statements that do. Getting statement boundaries wrong here shifts every
   downstream span. */

data work.semis;
   length note $ 60;

   note = "a semicolon ; in a double-quoted string";
   note = 'a semicolon ; in a single-quoted string';
   note = "an escaped "" quote and a ; together";
   note = 'it''s got both '' and ;';

   /* a semicolon ; inside a block comment */
   * a semicolon inside a statement comment does end it ;

   if note = ";" then put "just a semicolon";
;
;;;
   format note $60.;
run;

%let s = %str(;);
%put &s;
