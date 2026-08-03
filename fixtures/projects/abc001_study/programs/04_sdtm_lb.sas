/*---------------------------------------------------------------------------
  04_sdtm_lb.sas — SDTM LB with unit conversion to standard units.

  Produces : sdtm.lb
  Reads    : raw.labs, ref.lab_units
  Spec     : SDTM-IG 3.4, study spec section 3.5

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "macros/m_core.sas";

proc sort data=raw.labs out=work.labs;
   by subjid lbtestcd visitnum;
run;

/* The central lab reports in local units; the SAP requires SI. */
proc sql;
   create table work.lb_conv as
      select a.*, b.FACTOR, b.STD_UNIT
        from work.labs as a
        left join ref.lab_units as b
          on upcase(a.lbtestcd) = upcase(b.TESTCD)
         and upcase(a.lborresu) = upcase(b.ORIG_UNIT);
quit;

data sdtm.lb;
   set work.lb_conv;
   length STUDYID $20 DOMAIN $2 USUBJID $40 LBTESTCD $8 LBTEST $40
          LBCAT $40 LBORRESU $20 LBSTRESU $20 LBNRIND $8;

   STUDYID = "&studyid";
   DOMAIN  = "LB";
   USUBJID = catx("-", "&studyid", put(siteid, z3.), put(subjid, z4.));

   LBTESTCD = upcase(lbtestcd);
   LBTEST   = propcase(lbtest);
   LBCAT    = upcase(lbcat);
   LBORRES  = lborres;
   LBORRESU = lborresu;

   if not missing(FACTOR) then do;
      LBSTRESN = input(lborres, ?? best.) * FACTOR;
      LBSTRESU = STD_UNIT;
   end;
   else do;
      LBSTRESN = input(lborres, ?? best.);
      LBSTRESU = lborresu;
   end;
   LBSTRESC = put(LBSTRESN, best.);

   LBORNRLO = lbornrlo;
   LBORNRHI = lbornrhi;
   if not missing(FACTOR) then do;
      LBSTNRLO = input(lbornrlo, ?? best.) * FACTOR;
      LBSTNRHI = input(lbornrhi, ?? best.) * FACTOR;
   end;

   if      not missing(LBSTRESN) and LBSTRESN < LBSTNRLO then LBNRIND = "LOW";
   else if not missing(LBSTRESN) and LBSTRESN > LBSTNRHI then LBNRIND = "HIGH";
   else if not missing(LBSTRESN)                         then LBNRIND = "NORMAL";

   VISITNUM = visitnum;
   VISIT    = upcase(visit);
   LBDTC    = lbdtc;

   keep STUDYID DOMAIN USUBJID VISITNUM VISIT LBTESTCD LBTEST LBCAT
        LBORRES LBORRESU LBSTRESC LBSTRESN LBSTRESU
        LBORNRLO LBORNRHI LBSTNRLO LBSTNRHI LBNRIND LBDTC;
run;

proc sort data=sdtm.lb;
   by USUBJID LBTESTCD VISITNUM;
run;
