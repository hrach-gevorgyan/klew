/* The macro quoting functions. %str(;) contains a semicolon that does NOT
   end a statement, and %nrstr(&x) contains an ampersand that is NOT a macro
   reference. A lexer that scans for bare `;` or `&` gets both wrong, and the
   damage is silent — the statement boundary moves and every span after it
   is off. */

%let semi   = %str(;);
%let quoted = %str(a;b'c"d);
%let noresolve = %nrstr(&notavar and %notamacro);
%let path   = %bquote(C:\studies\abc001\data);
%let commas = %quote(one,two,three);

%macro emit(text=);
   %put &text;
%mend emit;

%emit(text=%str(semicolon ; inside a parameter));
%emit(text=%nrstr(&keep_me_literal));

%* This is a macro comment. It ends at the semicolon, not the newline;

%let joined = %superq(noresolve);

data work.q;
   x = "&semi";
   y = "%nrstr(&notavar)";
run;
