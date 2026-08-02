/*----------------------------------------------------------------------------
  Program   : study_setup.sas
  Study     : ABC-001
  Purpose   : Single point of configuration. Every library and every path used
              anywhere in this study is defined here and nowhere else.
  Inputs    : none
  Outputs   : librefs RAW, SDTM, ADAM, TFL; macro variables STUDYID, CUTOFF
  Notes     : Programs reference libraries by libref only. If the study moves,
              this file is the only one that changes.
  ----------------------------------------------------------------------------*/

%let studyid = ABC-001;
%let cutoff  = 2024-01-31;

/* The one place a filesystem path is allowed to appear. Set STUDY_ROOT in the
   calling environment to relocate the study without editing any program. */
%let study_root = %sysget(STUDY_ROOT);

%if %length(&study_root) = 0 %then %do;
   %put ERROR: STUDY_ROOT is not set. See docs/running.md.;
   %abort cancel;
%end;

libname raw  "&study_root/raw"  access=readonly;
libname sdtm "&study_root/sdtm";
libname adam "&study_root/adam";
libname tfl  "&study_root/tfl";

options nofmterr missing=' ' mprint;
