/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 01_setup.sas
  Purpose  : Library assignments and study-level macro variables.
  ----------------------------------------------------------------------*/

%let studyid = ABC-001;
%let cutoff  = 2024-01-31;

libname raw  "/data/study/raw";
libname sdtm "/data/study/sdtm";
libname adam "/data/study/adam";

options nofmterr missing=' ';
