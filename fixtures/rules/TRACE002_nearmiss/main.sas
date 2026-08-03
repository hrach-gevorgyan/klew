/* NEAR-MISS — an include that resolves inside the project. Shared code is
   fine; shared code outside the boundary is the finding. */
%include "macros/setup.sas";

data work.x;
   set sdtm.dm;
run;
