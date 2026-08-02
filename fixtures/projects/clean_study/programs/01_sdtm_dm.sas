/*----------------------------------------------------------------------------
  Program   : 01_sdtm_dm.sas
  Study     : ABC-001
  Purpose   : Derive the SDTM DM domain from the raw demography extract.
  Inputs    : RAW.DEMOG
  Outputs   : SDTM.DM
  Notes     : USUBJID is built once here and reused everywhere downstream.
  ----------------------------------------------------------------------------*/

%include "config/study_setup.sas";

data sdtm.dm;
   set raw.demog;

   attrib studyid length = $ 20 label = "Study Identifier"
          domain  length = $  2 label = "Domain Abbreviation"
          usubjid length = $ 20 label = "Unique Subject Identifier"
          subjid  length = $  8 label = "Subject Identifier for the Study"
          sex     length = $  1 label = "Sex"
          armcd   length = $  8 label = "Planned Arm Code"
          arm     length = $ 40 label = "Description of Planned Arm";

   studyid = "&studyid";
   domain  = "DM";
   subjid  = put(subject_number, z4.);
   usubjid = catx("-", studyid, siteid, subjid);

   sex   = upcase(substr(gender, 1, 1));
   armcd = upcase(treatment_code);

   /* Arm text is derived from the code so the two can never disagree. */
   select (armcd);
      when ("PBO")   arm = "Placebo";
      when ("DRUGX") arm = "DRUGX 10 mg";
      otherwise      arm = "Not Assigned";
   end;

   age     = floor(yrdif(birthdate, consentdate, "AGE"));
   ageu    = "YEARS";
   rfstdtc = put(firstdosedate, yymmdd10.);

   keep studyid domain usubjid subjid siteid sex age ageu armcd arm rfstdtc;
run;

proc sort data=sdtm.dm;
   by usubjid;
run;
