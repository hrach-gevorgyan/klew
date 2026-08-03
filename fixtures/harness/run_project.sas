/*----------------------------------------------------------------------
  Program  : run_project.sas
  Purpose  : Execute one fixture project end to end in a real SAS session.

  Nothing here edits a fixture. That is the whole constraint: the paths and
  the library conventions in those programs are the reason several findings
  fire, so the harness adapts to them and never the other way round.

    simple_study  one session, programs %included in order. 01_setup.sas
                  assigns librefs that programs 02+ rely on, and it names
                  /data/study/... literally — which is what HARD001 fires
                  on. So the harness creates that directory rather than
                  parameterising the path away.

    clean_study   each program is self-contained: it %includes
                  config/study_setup.sas itself, by a path relative to the
                  project root, and that file reads STUDY_ROOT from the
                  environment. So SYSIN must run with the project root as
                  the working directory, and STUDY_ROOT must be set.

  Usage:
     sas -sysin fixtures/harness/run_project.sas
         -set KLEW_PROJECT simple_study
         -set KLEW_REPO    /path/to/klew
         -log  out/simple_study.log
         -print out/simple_study.lst

  See fixtures/harness/README.md. Check the log with check_logs.mjs — a
  SAS run that fails still exits 0 often enough that reading the log is the
  only reliable verdict.
  ----------------------------------------------------------------------*/

%let project = %sysget(KLEW_PROJECT);
%let repo    = %sysget(KLEW_REPO);

%macro require(name, value);
   %if %length(&value) = 0 %then %do;
      %put ERROR: &name is not set. See fixtures/harness/README.md.;
      %abort cancel;
   %end;
%mend require;

%require(KLEW_PROJECT, &project)
%require(KLEW_REPO, &repo)

/* Creates one directory level. DLCREATEDIR acts when the libref is
   assigned, and only for the final level, so nesting is built up a level
   at a time by the caller. Avoids X commands, which NOXCMD blocks in most
   validated installations. */
%macro ensure_dir(path);
   options dlcreatedir;
   libname __mk "&path";
   %if &syslibrc ne 0 %then %do;
      %put ERROR: could not create or reach &path;
      %abort cancel;
   %end;
   libname __mk clear;
   options nodlcreatedir;
%mend ensure_dir;

%macro run_one(file);
   %put NOTE: KLEW-HARNESS running &file;
   %include "&file" / source2;
%mend run_one;

%macro harness;

   %if &project = simple_study %then %do;

      /* The literal path 01_setup.sas names. On Windows this resolves
         against the current drive; on Unix it needs a writable /data,
         which is the one place this harness may need a hand. */
      %ensure_dir(/data)
      %ensure_dir(/data/study)
      %ensure_dir(/data/study/raw)
      %ensure_dir(/data/study/sdtm)
      %ensure_dir(/data/study/adam)

      libname raw "/data/study/raw";
      %run_one(&repo/fixtures/harness/make_inputs.sas)
      libname raw clear;

      %let dir = &repo/fixtures/projects/simple_study/programs;
      %run_one(&dir/00_formats.sas)
      %run_one(&dir/01_setup.sas)
      %run_one(&dir/02_sdtm_dm.sas)
      %run_one(&dir/03_sdtm_ae.sas)
      %run_one(&dir/04_adam_adsl.sas)
      %run_one(&dir/05_adam_adae.sas)
      %run_one(&dir/06_tlf_ae_summary.sas)
      %run_one(&dir/07_listing_dm.sas)

   %end;
   %else %if &project = clean_study %then %do;

      %let root = %sysget(STUDY_ROOT);
      %require(STUDY_ROOT, &root)

      %ensure_dir(&root)
      %ensure_dir(&root/raw)
      %ensure_dir(&root/sdtm)
      %ensure_dir(&root/adam)
      %ensure_dir(&root/tfl)

      /* study_setup.sas opens RAW read-only, so the inputs are written
         before any program runs. */
      libname raw "&root/raw";
      %run_one(&repo/fixtures/harness/make_inputs.sas)
      libname raw clear;

      /* Each program %includes config/study_setup.sas by a relative path,
         so the project root has to be the working directory. */
      %let dir = &repo/fixtures/projects/clean_study;
      options sasautos = ("&dir/macros", sasautos);

      %run_one(&dir/programs/01_sdtm_dm.sas)
      %run_one(&dir/programs/02_sdtm_ae.sas)
      %run_one(&dir/programs/03_adam_adsl.sas)
      %run_one(&dir/programs/04_adam_adae.sas)
      %run_one(&dir/programs/05_tfl_ae_summary.sas)

   %end;
   %else %do;
      %put ERROR: &project is not a runnable project. Only simple_study and;
      %put ERROR- clean_study are expected to execute. See MANIFEST.md.;
      %abort cancel;
   %end;

   %put NOTE: KLEW-HARNESS finished &project;
%mend harness;

%harness
