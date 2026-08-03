/*---------------------------------------------------------------------------
  m_core.sas — the macro every program includes. Level 2 of the chain: it
  pulls in the date and flag layers, which pull in their own.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "macros/m_dates.sas";
%include "macros/m_flags.sas";

/* Stops the job with a readable message rather than letting a later step fail
   in a way nobody can trace. */
%macro assert_exists(ds=);
   %if not %sysfunc(exist(&ds)) %then %do;
      %put ERROR: required dataset &ds does not exist.;
      %abort cancel;
   %end;
%mend assert_exists;

/* Row count into a macro variable, for titles and denominators. */
%macro nobs(ds=, out=n);
   %global &out;
   proc sql noprint;
      select count(*) into :&out trimmed from &ds;
   quit;
%mend nobs;

/* Subject count within a population, used as every table's denominator. */
%macro bigN(ds=, where=1, trtvar=TRT01PN, out=bign);
   proc sql noprint;
      create table __bign as
         select &trtvar, count(distinct USUBJID) as N
           from &ds
          where &where
          group by &trtvar;
   quit;
%mend bigN;

/* Sorts and de-duplicates in one step — the pattern that appears in every
   study, usually copied rather than shared. */
%macro sortu(data=, out=, by=);
   proc sort data=&data out=&out nodupkey;
      by &by;
   run;
%mend sortu;

/* Merges treatment assignment onto any BDS dataset. */
%macro add_trt(data=, out=, adsl=adam.adsl);
   proc sql;
      create table &out as
         select a.*, b.TRT01P, b.TRT01PN, b.TRT01A, b.TRT01AN,
                b.SAFFL, b.ITTFL, b.TRTSDT, b.TRTEDT
           from &data as a
           left join &adsl as b
             on a.USUBJID = b.USUBJID;
   quit;
%mend add_trt;

/* Applies the standard ADaM variable attributes before a permanent write. */
%macro set_adam_labels(ds=);
   proc datasets library=work nolist;
      modify &ds;
         label USUBJID = "Unique Subject Identifier"
               STUDYID = "Study Identifier"
               TRT01P  = "Planned Treatment for Period 01"
               TRT01PN = "Planned Treatment for Period 01 (N)"
               SAFFL   = "Safety Population Flag"
               ITTFL   = "Intent-To-Treat Population Flag";
   quit;
%mend set_adam_labels;
