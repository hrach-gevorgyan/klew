/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 00_setup.sas
  Purpose  : Study root, global options, and the autocall path. Included by
             every driver as the first step of a run.
  Author   : Statistical Programming
  Created  : 2023-04-11
  ----------------------------------------------------------------------------
  The root is read from the environment so the same code runs unchanged in
  development, validation and production. Nothing below this line names a
  drive, a server or a person.
  ----------------------------------------------------------------------------*/

%global studyid root cutdate cutlabel;

%let studyid = XYZ001;

/* STUDY_ROOT is set by the batch harness. The fallback keeps an interactive
   session usable without editing this file, which is what stops people
   editing this file. */
%let root = %sysget(STUDY_ROOT);
%if %length(&root) = 0 %then %let root = ..;

/* The data cut this run reflects. Every title carries it, so a table can
   never be mistaken for one from an earlier lock. */
%let cutdate  = 2024-06-14;
%let cutlabel = Final Database Lock;

options mprint mlogic symbolgen source source2;
options missing = '.';
options nofmterr;
options validvarname = v7;
options dkricond = error dkrocond = error;

/* Shared macros. Autocall rather than %include so a program picks up the
   library without naming each file. */
filename mlib "&root/macros";
options mautosource sasautos = (mlib sasautos);

%put NOTE: XYZ001 setup complete. Root=&root Cut=&cutdate;
