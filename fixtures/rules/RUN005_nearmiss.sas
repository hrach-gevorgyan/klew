/*---------------------------------------------------------------------------
  00_setup.sas — library assignments and study constants.

  No data step and no proc, which is correct for a setup file. It is not
  empty: every statement here does something.
  ---------------------------------------------------------------------------*/

libname adam "adam";
libname sdtm "sdtm";

%let studyid = ABC-001;
%let dcut    = 2024-06-30;

options nofmterr validvarname=upcase;
