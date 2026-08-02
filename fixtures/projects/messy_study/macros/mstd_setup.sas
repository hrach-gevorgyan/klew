/*----------------------------------------------------------------------
  mstd_setup.sas - library assignments and study constants.
  Included by nearly every program: high fan-in by design.

  NOTE: this includes mstd_util.sas, which includes this file back.
        The circular include is deliberate.
  ----------------------------------------------------------------------*/

%let studyid  = ABC-001;
%let compound = DRUGX;
%let cutoff   = 2024-01-31;
%let outpath  = C:\studies\abc001\output;

libname raw     "\\fileserver\studies\abc001\raw";
libname sdtm    "/data/study/abc001/sdtm";
libname adam    "/data/study/abc001/adam";
libname qc      "/data/study/abc001/qc";
libname archive "/data/study/abc001/archive" access=readonly;

%include "macros/mstd_util.sas";

options nofmterr mprint mlogic symbolgen missing=' ';
