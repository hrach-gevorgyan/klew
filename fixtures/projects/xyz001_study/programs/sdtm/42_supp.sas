/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 42_supp.sas
  Purpose  : Build the supplemental qualifier datasets and RELREC.
  Inputs   : RAW.DISPOSITION, RAW.AE, SDTM.DM, SDTM.DS, SDTM.AE
  Output   : SDTM.SUPPDS, SDTM.SUPPAE, SDTM.RELREC
  Author   : Statistical Programming
  Created  : 2023-07-14
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Supplemental qualifiers carry what the CRF collected and the IG has no
  variable for. Both are real collected data, not derived, which is why they
  are here rather than in ADaM.
  ----------------------------------------------------------------------------*/

data sdtm.suppds;
   length STUDYID $8 RDOMAIN $2 USUBJID $20 IDVAR $8 IDVARVAL $20
          QNAM $8 QLABEL $40 QVAL $200 QORIG $20 QEVAL $20;

   set sdtm.ds (keep = STUDYID USUBJID DSSEQ DSDECOD where = (DSDECOD ne "COMPLETED"));

   RDOMAIN  = "DS";
   IDVAR    = "DSSEQ";
   IDVARVAL = strip(put(DSSEQ, best.));
   QNAM     = "DCSREAS";
   QLABEL   = "Reason for Discontinuation";
   QVAL     = strip(DSDECOD);
   QORIG    = "CRF";
   QEVAL    = "";

   keep STUDYID RDOMAIN USUBJID IDVAR IDVARVAL QNAM QLABEL QVAL QORIG QEVAL;
run;

data sdtm.suppae;
   length STUDYID $8 RDOMAIN $2 USUBJID $20 IDVAR $8 IDVARVAL $20
          QNAM $8 QLABEL $40 QVAL $200 QORIG $20;

   set sdtm.ae (keep = STUDYID USUBJID AESEQ AEDECOD);

   RDOMAIN  = "AE";
   IDVAR    = "AESEQ";
   IDVARVAL = strip(put(AESEQ, best.));
   QNAM     = "AETRTEM";
   QLABEL   = "Treatment Emergent Flag";
   QVAL     = "Y";
   QORIG    = "DERIVED";

   keep STUDYID RDOMAIN USUBJID IDVAR IDVARVAL QNAM QLABEL QVAL QORIG;
run;

/* An AE that led to discontinuation is related to the DS record that records
   the discontinuation. The reviewer follows this to check the two agree. */
data sdtm.relrec;
   length STUDYID $8 RDOMAIN $2 USUBJID $20 IDVAR $8 IDVARVAL $20
          RELTYPE $8 RELID $8;
   STUDYID = "&studyid"; USUBJID = ""; IDVARVAL = ""; RELTYPE = "";
   RDOMAIN = "AE"; IDVAR = "AESEQ"; RELID = "AEDISC"; output;
   RDOMAIN = "DS"; IDVAR = "DSSEQ"; RELID = "AEDISC"; output;
run;
