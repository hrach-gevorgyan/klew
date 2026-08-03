/*---------------------------------------------------------------------------
  study_setup.sas — libraries, study constants, and the analysis cut-off.

  STATUS: not executed in SAS. Written by hand for Klew's fixture corpus and
  validated by reading only. See fixtures/README.md.

  Included by every program. Nothing here writes a dataset, which is what
  makes it Setup rather than Production.
  ---------------------------------------------------------------------------*/

%let studyid   = ABC-001;
%let compound  = ABC123;
%let protocol  = ABC-001-301;
%let dcut      = 2026-03-31;
%let dcutn     = %sysfunc(inputn(&dcut, yymmdd10.));

/* Analysis populations, as defined in SAP section 4.2. */
%let poprand   = RANDFL = "Y";
%let popsaf    = SAFFL  = "Y";
%let popitt    = ITTFL  = "Y";
%let poppp     = PPROTFL = "Y";

/* Treatment arms, in the order they appear in every table. */
%let trt1      = Placebo;
%let trt2      = ABC123 50 mg;
%let trt3      = ABC123 100 mg;
%let ntrt      = 3;

/* Hardcoded roots. Deliberate: this is what a study looks like before anyone
   centralises the paths, and HARD001 must find them. */
libname raw    "/prod/studies/abc001/raw"           access=readonly;
libname sdtm   "/prod/studies/abc001/sdtm";
libname adam   "/prod/studies/abc001/adam";
libname tfl    "/prod/studies/abc001/tfl";
libname qc     "/prod/studies/abc001/qc";
libname dict   "/prod/global/dictionaries/meddra_27_0" access=readonly;
libname ref    "/prod/studies/abc001/reference"     access=readonly;

%let outpath = /prod/studies/abc001/output;

options mprint mlogic symbolgen nofmterr missing=" " validvarname=upcase;
options nodate nonumber orientation=landscape papersize=a4;
