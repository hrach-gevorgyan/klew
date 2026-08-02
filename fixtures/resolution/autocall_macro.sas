/* Macros that exist, but not in this project: autocall members on SASAUTOS,
   and a compiled catalog. "Not defined here" is not the same as "not defined",
   and TRACE003 must say which one it means or it will cry wolf on every
   project that uses a corporate macro library. */

options mautosource
        sasautos = ("macros" "/data/study/global/autocall" sasautos)
        mstored sasmstore = corpmac;

libname corpmac "/data/study/global/compiled" access=readonly;

%local_macro(inds=sdtm.dm);      /* defined in this project */

%corp_standard_header;           /* autocall, outside the project */
%gen_tlf_footer(study=&studyid); /* autocall, outside the project */
%stored_derive(inds=sdtm.ae);    /* compiled, in the CORPMAC catalog */

%macro local_macro(inds=);
   data work.local_out;
      set &inds;
   run;
%mend local_macro;
