/* NEAR-MISS — two things that must not be reported as undefined macros: a
   macro defined right here, and the macro language itself. %length and
   %sysfunc are the processor, not code anyone forgot to ship. */
%macro local_header(study=);
   title1 "Study &study";
%mend local_header;

%local_header(study=ABC-001);

data work.x;
   set sdtm.dm;
   if %length(ABC) > %sysfunc(max(1, 2)) then keep = 1;
run;
