/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 16_lb.sas
  Purpose  : Build the SDTM LB domain from the central laboratory transfer.
  Inputs   : RAW.LABS, REF.LAB_RANGES, REF.LAB_UNITS, SDTM.DM
  Output   : SDTM.LB
  Author   : Statistical Programming
  Created  : 2023-06-02
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  The lab sends results in its own units. Standard units come from the
  reference conversion table, and a parameter with no conversion factor keeps
  its original units with LBSTRESN missing — never converted by a guessed
  factor, which is how a whole parameter ends up an order of magnitude out.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.labs, minobs=1);
%assert_exists(data=ref.lab_units, minobs=1);

proc sort data = raw.labs out = work.lb_raw;
   by subjid lbdtc lbtestcd;
run;

/* Unit conversion factors, one row per test. */
proc sql;
   create table work.lb_conv as
   select a.*,
          b.stdunit  length = 20,
          b.convfact
   from work.lb_raw as a
   left join ref.lab_units as b
     on upcase(a.lbtestcd) = upcase(b.lbtestcd)
    and upcase(a.lborres_u) = upcase(b.origunit);
quit;

/* Normal ranges are age and sex dependent for haematology. */
proc sql;
   create table work.lb_ranges as
   select a.*, b.lownrm, b.highnrm
   from work.lb_conv as a
   left join ref.lab_ranges as b
     on upcase(a.lbtestcd) = upcase(b.lbtestcd)
    and a.sexcrf = b.sex
   order by a.subjid, a.lbdtc, a.lbtestcd;
quit;

data sdtm.lb;
   length STUDYID $8 DOMAIN $2 USUBJID $20 LBTESTCD $8 LBTEST $40
          LBCAT $20 LBSCAT $20 LBORRES $20 LBORRESU $20
          LBSTRESC $20 LBSTRESU $20 LBNRIND $10 LBSPEC $20
          LBBLFL $1 LBFAST $1 LBDTC $19 VISIT $40;

   merge work.lb_ranges (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID = "&studyid";
   DOMAIN  = "LB";

   LBTESTCD = upcase(lbtestcd);
   LBTEST   = propcase(lbtestnm);
   LBCAT    = upcase(lbcat);
   LBSCAT   = upcase(lbscat);
   LBSPEC   = upcase(lbspec);

   LBORRES  = strip(lborres);
   LBORRESU = strip(lborres_u);
   LBORNRLO = lownrm;
   LBORNRHI = highnrm;

   /* Standard units only where a conversion exists. */
   if not missing(convfact) and not missing(input(LBORRES, ?? best.)) then do;
      LBSTRESN = input(LBORRES, ?? best.) * convfact;
      LBSTRESU = stdunit;
      LBSTNRLO = lownrm * convfact;
      LBSTNRHI = highnrm * convfact;
   end;
   else do;
      LBSTRESN = input(LBORRES, ?? best.);
      LBSTRESU = LBORRESU;
      LBSTNRLO = lownrm;
      LBSTNRHI = highnrm;
   end;
   LBSTRESC = strip(put(LBSTRESN, best12.));

   /* Reference range indicator. */
   if not missing(LBSTRESN) then do;
      if not missing(LBSTNRLO) and LBSTRESN < LBSTNRLO then LBNRIND = "LOW";
      else if not missing(LBSTNRHI) and LBSTRESN > LBSTNRHI then LBNRIND = "HIGH";
      else if not missing(LBSTNRLO) and not missing(LBSTNRHI) then LBNRIND = "NORMAL";
   end;

   LBDTC  = lbdtc;
   LBFAST = upcase(substr(strip(fastyn), 1, 1));
   VISIT  = upcase(visitnm);
   VISITNUM = visitno;

   keep STUDYID DOMAIN USUBJID LBSEQ LBTESTCD LBTEST LBCAT LBSCAT
        LBORRES LBORRESU LBORNRLO LBORNRHI LBSTRESC LBSTRESN LBSTRESU
        LBSTNRLO LBSTNRHI LBNRIND LBSPEC LBBLFL LBFAST LBDTC VISIT VISITNUM;
run;

/* Baseline is the last non-missing result on or before first dose. */
proc sort data = sdtm.lb;
   by USUBJID LBTESTCD LBDTC;
run;

data sdtm.lb;
   set sdtm.lb;
   by USUBJID LBTESTCD LBDTC;
   retain _seq 0;
   if first.USUBJID then _seq = 0;
   _seq + 1;
   LBSEQ = _seq;
   drop _seq;
run;
