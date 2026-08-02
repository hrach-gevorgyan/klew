/* Libref assignment in every form that occurs. Two librefs pointing at the
   same physical path is the important one: SDTM.DM and SDTM2.DM are the same
   dataset, and treating them as two fragments the lineage graph in a way
   nobody notices. */

libname sdtm  "/data/study/abc001/sdtm";
libname sdtm2 "/data/study/abc001/sdtm";              /* same path, second libref */

libname both  ("/data/study/abc001/sdtm" "/data/study/abc001/archive");  /* concatenated */

libname xl xlsx "/data/study/abc001/raw/enrollment.xlsx";
libname dict "/data/study/global/dictionaries" access=readonly;

libname adam clear;
libname adam "/data/study/abc001/adam";

%let dynlib = /data/study/abc001/&period;
libname dyn "&dynlib";

filename rawtxt "/data/study/abc001/raw/labs.txt";
filename outdir "/data/study/abc001/output";
filename incl   "macros/mstd_setup.sas";

%include incl;

data work.same_thing_twice;
   set sdtm.dm sdtm2.dm;
run;

data work.from_excel;
   set xl."Enrolled Subjects"n;
run;

data work.from_text;
   infile rawtxt dlm="," dsd truncover firstobs=2;
   input subjid $ testcd $ result;
run;
