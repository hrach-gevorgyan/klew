/*---------------------------------------------------------------------------
  32_qc_adex.sas — independent QC of ADEX.

  Produces : qc.adex
  Reads    : sdtm.ex, adam.adsl, adam.adex
  Spec     : validation plan section 4.3

  Independently programmed from the spec, not from 16_adam_adex.sas. The
  cumulative dose is built by a different route on purpose: production sums
  dose times duration per interval, this sums the daily doses. Two routes to
  one number is what makes the comparison worth running.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

%assert_exists(ds=sdtm.ex);

data work.qc_daily;
   set sdtm.ex;
   %dtc2dt_first(dtc=EXSTDTC, out=__st);
   %dtc2dt_last(dtc=EXENDTC, out=__en);
   if missing(__st) or missing(__en) then delete;

   do __d = __st to __en;
      DOSEDT   = __d;
      DAILYDOS = EXDOSE;
      output;
   end;

   keep USUBJID DOSEDT DAILYDOS;
run;

proc sql;
   create table work.qc_total as
      select USUBJID,
             count(distinct DOSEDT) as QCDURD,
             sum(DAILYDOS)          as QCDOSE
        from work.qc_daily
       group by USUBJID;
quit;

data qc.adex;
   merge adam.adsl(keep=USUBJID TRT01PN SAFFL in=insl) work.qc_total(in=inqc);
   by USUBJID;
   if insl and inqc;

   length PARAMCD $8;
   PARAMCD = "EXDURTOT"; AVAL = QCDURD; output;
   PARAMCD = "EXCUMDOS"; AVAL = QCDOSE; output;

   keep USUBJID PARAMCD AVAL;
run;

proc sort data=qc.adex;
   by USUBJID PARAMCD;
run;

proc sort data=adam.adex(where=(PARAMCD in ("EXDURTOT", "EXCUMDOS")))
          out=work.prod_adex(keep=USUBJID PARAMCD AVAL);
   by USUBJID PARAMCD;
run;

proc compare base=work.prod_adex compare=qc.adex listall;
   id USUBJID PARAMCD;
run;

/* &sysinfo is the only place PROC COMPARE says whether it passed. A driver
   that runs unattended and never reads it has run a comparison that proves
   nothing. */
%if &sysinfo ne 0 %then %do;
   %put ERROR: ADEX QC comparison failed, sysinfo=&sysinfo;
   %abort cancel;
%end;
