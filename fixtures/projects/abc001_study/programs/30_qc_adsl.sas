/*---------------------------------------------------------------------------
  30_qc_adsl.sas - independent double programming of ADSL.

  Produces : qc.adsl, qc.adsl_compare
  Reads    : sdtm.dm, sdtm.ex, raw.disposition, adam.adsl
  Spec     : SAP section 4, QC plan section 3.1

  Written from the specification without reading 10_adam_adsl.sas, which is
  the point of double programming. The derivations here deliberately take a
  different route to the same answer.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

/*---------------------------------------------------------------------------
  Exposure, derived by a data step rather than SQL.
  ---------------------------------------------------------------------------*/

proc sort data=sdtm.ex out=work.qc_ex;
   by USUBJID EXSTDTC;
   where EXDOSE > 0;
run;

data work.qc_exposure;
   set work.qc_ex;
   by USUBJID;
   retain TRTSDT TRTEDT EXPDAYS CUMDOSE;

   %dtc2dt_first(dtc=EXSTDTC, out=__st);
   %dtc2dt_last(dtc=EXENDTC,  out=__en);
   if missing(__en) then __en = __st;

   if first.USUBJID then do;
      TRTSDT  = __st;
      TRTEDT  = __en;
      EXPDAYS = 0;
      CUMDOSE = 0;
   end;

   TRTSDT  = min(TRTSDT, __st);
   TRTEDT  = max(TRTEDT, __en);
   EXPDAYS + (__en - __st + 1);
   CUMDOSE + (EXDOSE * (__en - __st + 1));

   if last.USUBJID then output;
   format TRTSDT TRTEDT date9.;
   keep USUBJID TRTSDT TRTEDT EXPDAYS CUMDOSE;
run;

/*---------------------------------------------------------------------------
  Disposition and deviations.
  ---------------------------------------------------------------------------*/

data work.qc_disp;
   set raw.disposition;
   length USUBJID $40 COMPFL $1;
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));
   if upcase(eosstt) = "COMPLETED" then COMPFL = "Y";
   else COMPFL = "N";
   keep USUBJID COMPFL;
run;

proc sort data=work.qc_disp;
   by USUBJID;
run;

data work.qc_dv;
   set raw.deviations;
   length USUBJID $40;
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));
   if upcase(dvsev) = "MAJOR";
   keep USUBJID;
run;

proc sort data=work.qc_dv out=work.qc_dv_u nodupkey;
   by USUBJID;
run;

/*---------------------------------------------------------------------------
  Assembly.
  ---------------------------------------------------------------------------*/

data qc.adsl;
   merge sdtm.dm          (in=a)
         work.qc_exposure (in=b)
         work.qc_disp
         work.qc_dv_u     (in=d);
   by USUBJID;
   if a;

   length TRT01P $40 RANDFL SAFFL ITTFL PPROTFL $1 AGEGR1 $16;

   TRT01P = ARM;
   if      ARMCD = "PBO"  then TRT01PN = 1;
   else if ARMCD = "A50"  then TRT01PN = 2;
   else if ARMCD = "A100" then TRT01PN = 3;

   if ARMCD not in ("SCRNFAIL", "") then RANDFL = "Y";
   else RANDFL = "N";

   if RANDFL = "Y" and b then SAFFL = "Y";
   else SAFFL = "N";

   ITTFL = RANDFL;

   if ITTFL = "Y" and not d and EXPDAYS >= 28 then PPROTFL = "Y";
   else PPROTFL = "N";

   %agegroup(age=AGE, grpn=AGEGR1N, grp=AGEGR1);

   if missing(EXPDAYS) then EXPDAYS = 0;
   if missing(CUMDOSE) then CUMDOSE = 0;

   keep USUBJID TRT01P TRT01PN RANDFL SAFFL ITTFL PPROTFL
        AGE AGEGR1 AGEGR1N SEX TRTSDT TRTEDT EXPDAYS CUMDOSE COMPFL;
run;

proc sort data=qc.adsl;
   by USUBJID;
run;

/*---------------------------------------------------------------------------
  Comparison. A non-zero return code means the two implementations disagree
  and the discrepancy has to be resolved before the tables are released.
  ---------------------------------------------------------------------------*/

proc sort data=adam.adsl out=work.prod_adsl;
   by USUBJID;
run;

proc compare base=work.prod_adsl compare=qc.adsl
     out=qc.adsl_compare outnoequal outbase outcomp
     listall maxprint=(50,50);
   id USUBJID;
   var TRT01P TRT01PN RANDFL SAFFL ITTFL PPROTFL
       AGE AGEGR1 AGEGR1N SEX TRTSDT TRTEDT EXPDAYS CUMDOSE COMPFL;
run;

%put NOTE: PROC COMPARE for ADSL returned SYSINFO = &sysinfo;

%if &sysinfo ne 0 %then %do;
   %put WARNING: ADSL QC comparison found differences. See qc.adsl_compare.;
%end;
