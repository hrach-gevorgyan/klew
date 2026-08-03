/* NEAR-MISS — the paths are built from a root supplied by the environment,
   which is the fix HARD001 is asking for. A relative include is not an
   absolute path either, and neither is ordinary text containing a slash. */
%let study_root = %sysget(STUDY_ROOT);

libname raw "&study_root/raw";
libname sdtm "&study_root/sdtm";

%include "macros/setup.sas";

data work.x;
   set sdtm.dm;
   ratio = "1/2";
   label = "mg/dL";
run;
