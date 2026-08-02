/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 03_sdtm_ae.sas
  Purpose  : Build SDTM.AE from the raw adverse event log.
  Input    : RAW.AELOG
  Output   : SDTM.AE
  ----------------------------------------------------------------------*/

data sdtm.ae;
   set raw.aelog;

   length studyid $ 20 domain $ 2 usubjid $ 20;
   studyid = "ABC-001";
   domain  = "AE";
   usubjid = catx("-", studyid, siteid, put(subject_number, z4.));

   length aeterm $ 200 aedecod $ 100 aesev $ 10;
   aeterm  = strip(event_text);
   aedecod = strip(coded_term);
   aesev   = upcase(severity);

   aeser   = ifc(serious_flag = "Y", "Y", "N");
   aestdtc = put(onset_date, yymmdd10.);
   aeendtc = put(resolution_date, yymmdd10.);

   keep studyid domain usubjid aeterm aedecod aesev aeser aestdtc aeendtc;
run;

proc sort data=sdtm.ae;
   by usubjid aestdtc;
run;
