/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 12_ae.sas
  Purpose  : Build the SDTM AE domain from the adverse event CRF and the MedDRA coding file.
  Inputs   : RAW.AE, REF.MEDDRA, SDTM.DM
  Output   : SDTM.AE
  Author   : Statistical Programming
  Created  : 2023-05-15
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Coding is applied from the locked MedDRA file rather than re-derived here.
  An uncoded term is kept with a blank AEDECOD and reported by the coding
  listing — dropping it would hide an event from the safety review.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.ae, minobs=1);

proc sort data = raw.ae out = work.ae_raw;
   by subjid aeseq;
run;

/* MedDRA lookup. LEFT JOIN so an uncoded term survives with blank coding
   rather than disappearing from the domain. */
proc sql;
   create table work.ae_coded as
   select a.*,
          b.aedecod  as decod   length = 200,
          b.aebodsys as bodsys  length = 200,
          b.aeptcd   as ptcd,
          b.aebdsycd as bdsycd,
          b.dictver  as dictver length = 20
   from work.ae_raw as a
   left join ref.meddra as b
     on upcase(strip(a.aeterm)) = upcase(strip(b.verbatim))
   order by a.subjid, a.aeseq;
quit;

data sdtm.ae;
   length STUDYID $8 DOMAIN $2 USUBJID $20 AETERM $200 AEMODIFY $200
          AEDECOD $200 AEBODSYS $200 AESEV $10 AESER $1 AEACN $30
          AEREL $20 AEOUT $30 AESCAN $1 AESCONG $1 AESDISAB $1 AESDTH $1
          AESHOSP $1 AESLIFE $1 AESOD $1
          AESTDTC AEENDTC $10 EPOCH $20;

   merge work.ae_coded (in = a) sdtm.dm (in = b keep = SUBJID USUBJID RFSTDTC RFENDTC);
   by subjid;
   if a;

   STUDYID = "&studyid";
   DOMAIN  = "AE";

   AESEQ    = aeseq;
   AETERM   = strip(aeterm);
   AEMODIFY = strip(aemodify);
   AEDECOD  = strip(decod);
   AEBODSYS = strip(bodsys);

   AESEV = upcase(aesevcrf);
   AESER = upcase(substr(strip(aesercrf), 1, 1));
   AEREL = upcase(aerelcrf);
   AEOUT = upcase(aeoutcrf);
   AEACN = upcase(aeacncrf);

   /* Seriousness criteria. A serious event must carry at least one. */
   AESDTH   = upcase(substr(strip(sercrf_death),  1, 1));
   AESLIFE  = upcase(substr(strip(sercrf_life),   1, 1));
   AESHOSP  = upcase(substr(strip(sercrf_hosp),   1, 1));
   AESDISAB = upcase(substr(strip(sercrf_disab),  1, 1));
   AESCONG  = upcase(substr(strip(sercrf_cong),   1, 1));
   AESOD    = upcase(substr(strip(sercrf_other),  1, 1));
   AESCAN   = upcase(substr(strip(sercrf_cancer), 1, 1));

   AESTDTC = aestdtc;
   AEENDTC = aeendtc;

   /* EPOCH from the treatment period boundaries in DM. */
   if not missing(AESTDTC) and not missing(RFSTDTC) then do;
      if AESTDTC < RFSTDTC then EPOCH = "SCREENING";
      else if missing(RFENDTC) or AESTDTC <= RFENDTC then EPOCH = "TREATMENT";
      else EPOCH = "FOLLOW-UP";
   end;

   keep STUDYID DOMAIN USUBJID AESEQ AETERM AEMODIFY AEDECOD AEBODSYS
        AESEV AESER AEACN AEREL AEOUT AESCAN AESCONG AESDISAB AESDTH
        AESHOSP AESLIFE AESOD AESTDTC AEENDTC EPOCH;
run;

proc sort data = sdtm.ae;
   by USUBJID AESTDTC AEDECOD;
run;

/* Terms the coding file did not resolve. Reviewed at every cut. */
proc print data = sdtm.ae (where = (missing(AEDECOD))) noobs;
   var USUBJID AETERM AESTDTC;
   title3 "AE terms awaiting MedDRA coding";
run;
title3;
