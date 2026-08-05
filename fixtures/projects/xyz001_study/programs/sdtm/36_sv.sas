/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 36_sv.sas
  Purpose  : Build the SDTM SV domain: one record per subject per visit attended.
  Inputs   : RAW.VISITS, SDTM.DM
  Output   : SDTM.SV
  Author   : Statistical Programming
  Created  : 2023-07-07
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  A visit that was scheduled and not attended has no SV record. The
  disposition and compliance tables count attendance off this domain, so an
  imputed row here becomes a subject who appears to have attended.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.visits, minobs=1);

proc sort data = raw.visits out = work.sv_raw;
   by subjid visitno;
run;

data sdtm.sv;
   length STUDYID $8 DOMAIN $2 USUBJID $20 VISIT $40 SVSTDTC SVENDTC $10 EPOCH $20;

   merge work.sv_raw (in = a) sdtm.dm (in = b keep = SUBJID USUBJID RFSTDTC RFENDTC);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "SV";
   VISITNUM = visitno;
   VISIT    = put(visitno, avisitnf.);
   SVSTDTC  = svdtc;
   SVENDTC  = svdtc;

   if not missing(SVSTDTC) and not missing(RFSTDTC) then do;
      if SVSTDTC < RFSTDTC then EPOCH = "SCREENING";
      else if missing(RFENDTC) or SVSTDTC <= RFENDTC then EPOCH = "TREATMENT";
      else EPOCH = "FOLLOW-UP";
   end;

   keep STUDYID DOMAIN USUBJID VISIT VISITNUM SVSTDTC SVENDTC EPOCH;
run;
