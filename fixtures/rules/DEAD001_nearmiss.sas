/* NEAR-MISS — two macros that are called, one of them indirectly. %body is
   passed by name and invoked as %&which, which produces no call token at all.
   Asserting it is dead would be wrong about working code. */
%macro body;
   proc print data=work.x;
   run;
%mend body;

%macro wrapper(which=);
   %&which;
%mend wrapper;

%wrapper(which=body);
