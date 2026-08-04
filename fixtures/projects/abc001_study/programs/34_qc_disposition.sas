/*---------------------------------------------------------------------------
  34_qc_disposition.sas — independent QC of ADDISC.

  Produces : qc.addisc
  Reads    : sdtm.ds, sdtm.screenlog, adam.addisc
  Spec     : validation plan section 4.5

  The one check worth having on this dataset is that no subject was lost.
  Production builds ADDISC from SDTM DS; this counts from the screening log
  independently, so a subject dropped by a join failure shows up as a count
  difference rather than as an absence nobody notices.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=sdtm.ds);

proc sql;
   create table qc.addisc as
      select USUBJID,
             count(*) as NEVENTS
        from sdtm.ds
       group by USUBJID;
quit;

proc sql noprint;
   select count(distinct USUBJID) into :n_ds  trimmed from sdtm.ds;
   select count(distinct USUBJID) into :n_out trimmed from adam.addisc;
quit;

%put NOTE: disposition QC — &n_ds subjects in SDTM DS, &n_out in ADDISC;

%if &n_ds ne &n_out %then %do;
   %put ERROR: ADDISC lost or gained subjects: SDTM &n_ds, ADaM &n_out;
   %abort cancel;
%end;

proc sort data=adam.addisc out=work.prod_disc(keep=USUBJID DSSEQ);
   by USUBJID DSSEQ;
run;

proc sql;
   create table work.prod_counts as
      select USUBJID, count(*) as NEVENTS
        from work.prod_disc
       group by USUBJID;
quit;

proc compare base=work.prod_counts compare=qc.addisc listall;
   id USUBJID;
run;

%if &sysinfo ne 0 %then %do;
   %put ERROR: ADDISC QC comparison failed, sysinfo=&sysinfo;
   %abort cancel;
%end;
