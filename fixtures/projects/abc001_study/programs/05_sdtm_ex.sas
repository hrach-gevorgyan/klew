/*---------------------------------------------------------------------------
  05_sdtm_ex.sas — SDTM EX, collapsing daily dosing into exposure periods.

  Produces : sdtm.ex
  Reads    : raw.exposure
  Spec     : SDTM-IG 3.4, study spec section 3.3

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

proc sort data=raw.exposure out=work.ex_raw;
   by subjid exstdtc;
run;

/* Consecutive days at the same dose collapse into one EX record. A new
   record starts when the dose changes or a gap appears. */
data work.ex_periods;
   set work.ex_raw;
   by subjid;

   %dtc2dt(dtc=exstdtc, out=__dt);

   retain __prevdose __prevdt __period;
   if first.subjid then do;
      __period  = 1;
      __prevdose = .;
      __prevdt   = .;
   end;
   else if exdose ne __prevdose or __dt > __prevdt + 1 then __period + 1;

   __prevdose = exdose;
   __prevdt   = __dt;
run;

proc sql;
   create table work.ex_collapsed as
      select subjid, siteid, __period, exdose, exdosu, extrt,
             min(exstdtc) as EXSTDTC length=19,
             max(exendtc) as EXENDTC length=19
        from work.ex_periods
       group by subjid, siteid, __period, exdose, exdosu, extrt;
quit;

data sdtm.ex;
   set work.ex_collapsed;
   length STUDYID $20 DOMAIN $2 USUBJID $40 EXTRT $40 EXDOSU $20;

   STUDYID = "&studyid";
   DOMAIN  = "EX";
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));
   EXSEQ   = __period;
   EXTRT   = upcase(extrt);
   EXDOSE  = exdose;
   EXDOSU  = upcase(exdosu);

   keep STUDYID DOMAIN USUBJID EXSEQ EXTRT EXDOSE EXDOSU EXSTDTC EXENDTC;
run;

proc sort data=sdtm.ex;
   by USUBJID EXSEQ;
run;
