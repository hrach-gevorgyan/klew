/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 22_mh.sas
  Purpose  : Build the SDTM MH domain from the medical history CRF.
  Inputs   : RAW.MEDHIST, REF.MEDDRA, SDTM.DM
  Output   : SDTM.MH
  Author   : Statistical Programming
  Created  : 2023-06-12
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  History is collected as ongoing or resolved at screening. A condition that
  starts after first dose is an adverse event, not history, and the reconcil-
  iation listing checks that nothing appears in both.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.medhist, minobs=1);

proc sort data = raw.medhist out = work.mh_raw;
   by subjid mhseq;
run;

proc sql;
   create table work.mh_coded as
   select a.*, b.aedecod as mhdecod length = 200, b.aebodsys as mhbodsys length = 200
   from work.mh_raw as a
   left join ref.meddra as b
     on upcase(strip(a.mhterm)) = upcase(strip(b.verbatim));
quit;

proc sort data = work.mh_coded;
   by subjid;
run;

data sdtm.mh;
   length STUDYID $8 DOMAIN $2 USUBJID $20 MHTERM $200 MHDECOD $200
          MHBODSYS $200 MHCAT $20 MHONGO $1 MHSTDTC MHENDTC $10;

   merge work.mh_coded (in = inmh) sdtm.dm (keep = SUBJID USUBJID);
   by subjid;
   if inmh;

   STUDYID  = "&studyid";
   DOMAIN   = "MH";
   MHSEQ    = mhseq;
   MHTERM   = strip(mhterm);
   MHDECOD  = strip(mhdecod);
   MHBODSYS = strip(mhbodsys);
   MHCAT    = "GENERAL MEDICAL HISTORY";
   MHONGO   = upcase(substr(strip(ongoing), 1, 1));
   MHSTDTC  = mhstdtc;
   MHENDTC  = mhendtc;

   keep STUDYID DOMAIN USUBJID MHSEQ MHTERM MHDECOD MHBODSYS MHCAT
        MHONGO MHSTDTC MHENDTC;
run;

proc sort data = sdtm.mh;
   by USUBJID MHSTDTC;
run;
