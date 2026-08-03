/*---------------------------------------------------------------------------
  31_qc_adae.sas - independent double programming of ADAE.

  Produces : qc.adae, qc.adae_compare
  Reads    : sdtm.ae, adam.adsl, adam.adae
  Spec     : SAP section 6.2, QC plan section 3.2

  The occurrence flags are the part worth double programming: AOCCFL, AOCCSFL
  and AOCCPFL decide every count in table 14.3.1, and an error in them
  double-counts subjects in a way the totals do not reveal.

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

proc sql;
   create table work.qc_ae as
      select a.USUBJID, a.AEDECOD, a.AEBODSYS, a.AESTDTC, a.AESEV, a.AESER,
             a.AEREL, a.AEOUT,
             b.TRT01P, b.TRT01PN, b.SAFFL, b.TRTSDT, b.TRTEDT
        from sdtm.ae as a
        inner join adam.adsl as b
          on a.USUBJID = b.USUBJID;
quit;

data work.qc_flags;
   set work.qc_ae;
   length TRTEMFL ASEV $10;

   %dtc2dt_first(dtc=AESTDTC, out=ASTDT);
   format ASTDT date9.;

   /* Same window as production, expressed directly rather than through the
      ADSL variables, so a mistake in TRTEMW1 would not be reproduced here. */
   if missing(ASTDT) then TRTEMFL = "Y";
   else if ASTDT >= TRTSDT and (missing(TRTEDT) or ASTDT <= TRTEDT + 30)
      then TRTEMFL = "Y";
   else TRTEMFL = "N";

   ASEV = upcase(AESEV);
   if      ASEV = "MILD"     then ASEVN = 1;
   else if ASEV = "MODERATE" then ASEVN = 2;
   else if ASEV = "SEVERE"   then ASEVN = 3;

   if TRTEMFL = "Y";
run;

/* Occurrence flags via SQL rather than by-group processing. */
proc sql;
   create table work.qc_occ as
      select a.*,
             case when a.ASTDT = b.MINDT and a.AEDECOD = b.MINPT
                  then "Y" else "" end as AOCCFL length=1
        from work.qc_flags as a
        left join (select USUBJID, min(ASTDT) as MINDT,
                          min(AEDECOD) as MINPT
                     from work.qc_flags
                    group by USUBJID) as b
          on a.USUBJID = b.USUBJID;
quit;

proc sort data=work.qc_occ;
   by USUBJID AEBODSYS AEDECOD ASTDT;
run;

data qc.adae;
   set work.qc_occ;
   by USUBJID AEBODSYS AEDECOD;
   length AOCCSFL AOCCPFL $1;

   if first.AEBODSYS then AOCCSFL = "Y";
   else AOCCSFL = "";

   if first.AEDECOD then AOCCPFL = "Y";
   else AOCCPFL = "";

   keep USUBJID TRT01P TRT01PN SAFFL AEDECOD AEBODSYS ASTDT
        ASEV ASEVN AESER TRTEMFL AOCCSFL AOCCPFL;
run;

/*---------------------------------------------------------------------------
  Comparison, restricted to the flags. The production dataset carries many
  more variables and comparing all of them would bury a real difference.
  ---------------------------------------------------------------------------*/

proc sort data=adam.adae out=work.prod_adae
     (keep=USUBJID AEDECOD AEBODSYS ASTDT ASEVN TRTEMFL AOCCSFL AOCCPFL);
   by USUBJID AEBODSYS AEDECOD ASTDT;
run;

proc compare base=work.prod_adae compare=qc.adae
     out=qc.adae_compare outnoequal listall maxprint=(50,50);
   id USUBJID AEBODSYS AEDECOD ASTDT;
   var ASEVN TRTEMFL AOCCSFL AOCCPFL;
run;

%put NOTE: PROC COMPARE for ADAE returned SYSINFO = &sysinfo;
