/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 34_pc.sas
  Purpose  : Build the SDTM PC domain from the bioanalytical laboratory transfer.
  Inputs   : RAW.PKCONC, SDTM.DM
  Output   : SDTM.PC
  Author   : Statistical Programming
  Created  : 2023-07-03
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Concentrations below the limit of quantification are kept as records with
  PCSTRESC set to the reported text and PCSTRESN missing. Substituting zero or
  half the LLOQ is an analysis decision and belongs in ADPC, not here.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.pkconc, minobs=1);

proc sort data = raw.pkconc out = work.pc_raw;
   by subjid pcdtc;
run;

data sdtm.pc;
   length STUDYID $8 DOMAIN $2 USUBJID $20 PCTESTCD $8 PCTEST $40
          PCSPEC $20 PCORRES $20 PCORRESU $20 PCSTRESC $20 PCSTRESU $20
          PCLLOQ 8 PCDTC $19 PCTPT $40 VISIT $40;

   merge work.pc_raw (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "PC";
   PCTESTCD = "XYZ";
   PCTEST   = "XYZ Plasma Concentration";
   PCSPEC   = "PLASMA";
   PCORRES  = strip(concres);
   PCORRESU = "ng/mL";
   PCLLOQ   = 0.5;

   if upcase(strip(PCORRES)) in ("BLQ", "<LLOQ", "NQ") then do;
      PCSTRESC = strip(PCORRES);
      PCSTRESN = .;
   end;
   else do;
      PCSTRESN = input(PCORRES, ?? best.);
      PCSTRESC = strip(put(PCSTRESN, best12.));
   end;
   PCSTRESU = PCORRESU;

   PCDTC = pcdtc;
   PCTPT = strip(timepoint);
   PCTPTNUM = tptnum;
   VISITNUM = visitno;
   VISIT    = put(visitno, avisitnf.);

   keep STUDYID DOMAIN USUBJID PCSEQ PCTESTCD PCTEST PCSPEC PCORRES
        PCORRESU PCSTRESC PCSTRESN PCSTRESU PCLLOQ PCDTC PCTPT PCTPTNUM
        VISIT VISITNUM;
run;
