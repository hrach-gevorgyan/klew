/*----------------------------------------------------------------------------
  Program   : 02_sdtm_ae.sas
  Study     : ABC-001
  Purpose   : Derive the SDTM AE domain from the raw adverse event log.
  Inputs    : RAW.AELOG
  Outputs   : SDTM.AE
  Notes     : Coding is assumed complete upstream; verbatim terms are carried
              through unchanged for traceability.
  ----------------------------------------------------------------------------*/

%include "config/study_setup.sas";

data sdtm.ae;
   set raw.aelog;

   attrib studyid length = $  20 label = "Study Identifier"
          domain  length = $   2 label = "Domain Abbreviation"
          usubjid length = $  20 label = "Unique Subject Identifier"
          aeterm  length = $ 200 label = "Reported Term for the Adverse Event"
          aedecod length = $ 100 label = "Dictionary-Derived Term"
          aesev   length = $  10 label = "Severity/Intensity";

   studyid = "&studyid";
   domain  = "AE";
   usubjid = catx("-", studyid, siteid, put(subject_number, z4.));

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
