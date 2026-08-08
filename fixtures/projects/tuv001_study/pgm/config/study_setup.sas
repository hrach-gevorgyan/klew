/*****************************************************************************/
/* study_setup.sas                                                          */
/* Libraries, global options, and study-wide constants for TUV-001.         */
/* %include "pgm/config/study_setup.sas" at the top of every program.       */
/*****************************************************************************/

%let studyid = TUV-001;
%let cutoffdt = 15FEB2025;

libname raw  "data/raw" access=readonly;
libname sdtm "data/sdtm";
libname adam "data/adam";

options nocenter validvarname=v7 mprint mlogic symbolgen;

/* Randomization ratio and stratification, referenced by ADaM and TFL       */
/* programs that need to describe the design without re-typing it.         */
%let randratio = 2:1;
%let strat1 = ECOG PS (0 vs 1);
%let strat2 = Prior lines of therapy (1 vs >=2);
%let strat3 = Region (Asia vs Rest of World);
